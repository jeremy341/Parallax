//! Slack, off unless the server has both the app's signing secret and its bot token. A slash command answers the person
//! who typed it, and nobody else; the optional evening summary goes to them as a direct message. Nothing is posted to
//! a channel. Request signing and `chat.postMessage` follow docs.slack.dev.

use std::time::Duration;

use anyhow::Result;
use chrono::{DateTime, NaiveDate, Timelike};
use chrono_tz::Tz;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use reqwest::{Method, Url};
use ring::hmac;
use serde_json::{json, Value};
use tokio::time::MissedTickBehavior;

use crate::api::goals::progress;
use crate::util::{short, Res};
use crate::{outbound, totals, St};

pub const DEFAULT_URL: &str = "https://slack.com";
/// How far a request's time may be from ours.
const WINDOW: f64 = 300.0;
/// The local hour from which the day's summary goes out.
pub const SUMMARY_HOUR: u32 = 21;
const TRIES: i32 = 3;
const TICK: Duration = Duration::from_secs(300);
const MAX_ANSWER: usize = 64 * 1024;

#[derive(Clone)]
pub struct Slack {
    pub signing_secret: String,
    pub bot_token: String,
    pub url: String,
}

/// Neither secret is ever printed.
impl std::fmt::Debug for Slack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Slack").field("url", &self.url).finish_non_exhaustive()
    }
}

/// Slack's `v0` signature over the time and the body as it came.
pub fn signature(secret: &str, timestamp: &str, body: &[u8]) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes());
    let mut message = format!("v0:{timestamp}:").into_bytes();
    message.extend_from_slice(body);
    let tag = hmac::sign(&key, &message);
    format!("v0={}", tag.as_ref().iter().map(|b| format!("{b:02x}")).collect::<String>())
}

/// Whether the request is from Slack and recent.
pub fn verify(secret: &str, timestamp: &str, body: &[u8], given: &str, now: f64) -> bool {
    let Ok(at) = timestamp.parse::<u64>() else { return false };
    let expected = signature(secret, timestamp, body);
    let same = expected.len() == given.len()
        && expected.bytes().zip(given.bytes()).fold(0u8, |diff, (a, b)| diff | (a ^ b)) == 0;
    same && (now - at as f64).abs() <= WINDOW
}

/// Slack reads `<`, `>` and `&` as markup, which a project's name must not be.
fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Today's counted time and how the goals stand, and the day's total.
pub async fn summary(st: &St, user_id: i64, tz: Tz, now: f64) -> Res<(String, f64)> {
    let (goals, counted) = progress(st, user_id, tz, now).await?;
    let today = totals::of(&counted.day, None);
    let mut text = format!("Today: {} counted.", short(today));
    for g in goals {
        let period = match g.period.as_str() {
            "day" if g.off_today => "Today's goal (day off)",
            "day" => "Today's goal",
            "week" => "This week's goal",
            _ => "This month's goal",
        };
        let mut project = g.project.map(|p| format!(" for {}", escape(&p))).unwrap_or_default();
        if !g.languages.is_empty() {
            project.push_str(&format!(" in {}", escape(&g.languages.join(", "))));
        }
        let percent = (g.done_s * 100.0 / g.target_s as f64).floor() as i64;
        text.push_str(&format!("\n• {period}{project}: {} of {} ({percent}%)", short(g.done_s), short(g.target_s as f64)));
    }
    Ok((text, today))
}

pub enum Posted {
    Sent,
    /// The message can't reach this person.
    Unreachable,
    /// The app's token or permissions are wrong, which only whoever runs the server can put right.
    Setup(String),
    Later,
}

async fn post(st: &St, slack: &Slack, user: &str, text: &str) -> Posted {
    let Ok(url) = Url::parse(&format!("{}/api/chat.postMessage", slack.url)) else { return Posted::Later };
    let Ok(mut auth) = HeaderValue::from_str(&format!("Bearer {}", slack.bot_token)) else {
        return Posted::Setup("bad-token".into());
    };
    auth.set_sensitive(true);
    let mut headers = HeaderMap::new();
    headers.insert(AUTHORIZATION, auth);
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json; charset=utf-8"));
    let body = json!({ "channel": user, "text": text }).to_string().into_bytes();
    let Ok((status, answer)) = outbound::exchange(&url, Method::POST, headers, body, MAX_ANSWER, st.config.test_mode()).await else {
        return Posted::Later;
    };
    let answer: Value = serde_json::from_slice(&answer).unwrap_or(Value::Null);
    if status == 200 && answer["ok"] == true {
        return Posted::Sent;
    }
    match answer["error"].as_str().unwrap_or("") {
        "account_inactive" | "channel_not_found" | "messages_tab_disabled" | "user_not_found" => Posted::Unreachable,
        e @ ("invalid_auth" | "not_authed" | "token_revoked" | "token_expired" | "missing_scope") => Posted::Setup(e.into()),
        _ => Posted::Later,
    }
}

/// Sends the summaries that are due. `now` is a parameter so tests can pick the time.
pub async fn send_due(st: &St, now: f64) -> Result<usize> {
    let Some(slack) = st.config.slack.clone() else { return Ok(0) };
    let rows = st
        .pool
        .get()
        .await?
        .query(
            "SELECT l.user_id, l.slack_user_id, u.timezone, l.daily_sent_on FROM slack_links l
             JOIN users u ON u.id = l.user_id WHERE l.daily AND u.trust <> 'banned' ORDER BY l.user_id",
            &[],
        )
        .await?;
    let mut sent = 0;
    for row in rows {
        let (user_id, slack_user, zone): (i64, String, String) = (row.get(0), row.get(1), row.get(2));
        let tz: Tz = zone.parse().unwrap_or(chrono_tz::UTC);
        let Some(local) = DateTime::from_timestamp(now as i64, 0).map(|t| t.with_timezone(&tz)) else { continue };
        let today = local.date_naive();
        if local.hour() < SUMMARY_HOUR || row.get::<_, Option<NaiveDate>>(3) == Some(today) {
            continue;
        }
        let Ok((text, total)) = summary(st, user_id, tz, now).await else {
            tracing::warn!(user = user_id, "putting the Slack summary together failed");
            continue;
        };
        // Claimed before sending, so it can't go twice. A day with nothing counted sends nothing.
        let claimed = st
            .pool
            .get()
            .await?
            .execute(
                "UPDATE slack_links SET daily_sent_on = $2 WHERE user_id = $1 AND daily AND daily_sent_on IS DISTINCT FROM $2",
                &[&user_id, &today],
            )
            .await?;
        if claimed == 0 || total < 60.0 {
            continue;
        }
        let outcome = post(st, &slack, &slack_user, &text).await;
        let c = st.pool.get().await?;
        match outcome {
            Posted::Sent => {
                sent += 1;
                c.execute("UPDATE slack_links SET daily_tries = 0 WHERE user_id = $1", &[&user_id]).await?;
            }
            Posted::Unreachable => {
                c.execute("UPDATE slack_links SET daily = FALSE WHERE user_id = $1", &[&user_id]).await?;
            }
            Posted::Setup(error) => {
                c.execute("UPDATE slack_links SET daily_sent_on = NULL WHERE user_id = $1", &[&user_id]).await?;
                tracing::warn!(error, "Slack refused the app's token; summaries are waiting");
                break;
            }
            Posted::Later => {
                // Tried again on the next passes, then left for the day.
                c.execute(
                    "UPDATE slack_links SET daily_tries = CASE WHEN daily_tries + 1 >= $2 THEN 0 ELSE daily_tries + 1 END,
                         daily_sent_on = CASE WHEN daily_tries + 1 >= $2 THEN daily_sent_on ELSE NULL END
                     WHERE user_id = $1",
                    &[&user_id, &TRIES],
                )
                .await?;
            }
        }
    }
    Ok(sent)
}

pub async fn run(st: St) {
    if st.config.slack.is_none() {
        return;
    }
    let mut tick = tokio::time::interval(TICK);
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        tick.tick().await;
        if let Err(e) = send_due(&st, crate::util::now()).await {
            tracing::warn!(error = format!("{e:#}"), "the Slack summary pass failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signature_covers_the_time_and_the_body_and_ages_out() {
        let good = signature("s", "1000", b"text=today");
        assert!(verify("s", "1000", b"text=today", &good, 1000.0));
        assert!(verify("s", "1000", b"text=today", &good, 1300.0));
        assert!(!verify("s", "1000", b"text=today", &good, 1301.0));
        assert!(!verify("s", "1000", b"text=today", &good, 699.0));
        assert!(!verify("s", "1001", b"text=today", &good, 1000.0));
        assert!(!verify("s", "1000", b"text=link", &good, 1000.0));
        assert!(!verify("other", "1000", b"text=today", &good, 1000.0));
        assert!(!verify("s", "soon", b"text=today", &good, 1000.0));
    }
}

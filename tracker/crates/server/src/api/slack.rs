//! The slash command Slack calls, and the dashboard's side of linking an account to it.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono_tz::Tz;
use reqwest::Url;
use serde::Deserialize;
use serde_json::{json, Value};

use super::app::{reply, signed};
use crate::auth::{MaybeSignedIn, Session};
use crate::limits::{self, Bucket};
use crate::slack::{self, SUMMARY_HOUR};
use crate::util::{err, hash, now, random_bytes, Res};
use crate::St;

const CODE_MINUTES: i32 = 10;
/// No 0, 1, I or O, which are easy to mistype.
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub fn routes() -> Router<St> {
    Router::new()
        .route("/api/app/slack", get(status))
        .route("/api/app/slack/code", post(code))
        .route("/api/app/slack/unlink", post(unlink))
        .route("/api/app/slack/daily", post(daily))
}

async fn status_body(st: &St, s: Option<Session>) -> Res<Value> {
    let u = signed(s)?.user;
    let link = st
        .pool
        .get()
        .await?
        .query_opt("SELECT slack_user_id, daily FROM slack_links WHERE user_id = $1", &[&u.id])
        .await?;
    Ok(json!({
        "available": st.config.slack.is_some(),
        "linked": link.as_ref().map(|r| r.get::<_, String>(0)),
        "daily": link.as_ref().is_some_and(|r| r.get(1)),
        "daily_hour": SUMMARY_HOUR,
    }))
}

async fn status(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(status_body(&st, s).await)
}

#[derive(Deserialize)]
struct Csrf {
    csrf: String,
}

fn checked(s: Option<Session>, csrf: &str) -> Res<Session> {
    let s = signed(s)?;
    s.check_csrf(csrf)?;
    Ok(s)
}

/// A code to type into Slack. Making a new one ends the one before.
async fn code_body(st: &St, s: Option<Session>, req: Csrf) -> Res<Value> {
    let s = checked(s, &req.csrf)?;
    if st.config.slack.is_none() {
        return Err(err(StatusCode::NOT_FOUND, "This server has no Slack app."));
    }
    let code: String = random_bytes::<10>()?.iter().map(|b| ALPHABET[usize::from(b % 32)] as char).collect();
    st.pool
        .get()
        .await?
        .execute(
            "INSERT INTO slack_link_codes (code_hash, user_id, expires_at) VALUES ($1, $2, now() + make_interval(mins => $3))
             ON CONFLICT (user_id) DO UPDATE SET code_hash = EXCLUDED.code_hash, expires_at = EXCLUDED.expires_at",
            &[&hash(&code), &s.user.id, &CODE_MINUTES],
        )
        .await?;
    Ok(json!({ "code": code, "minutes": CODE_MINUTES }))
}

async fn code(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<Csrf>) -> Response {
    reply(code_body(&st, s, req).await)
}

async fn unlink_body(st: &St, s: Option<Session>, req: Csrf) -> Res<Value> {
    let s = checked(s, &req.csrf)?;
    let c = st.pool.get().await?;
    c.execute("DELETE FROM slack_links WHERE user_id = $1", &[&s.user.id]).await?;
    c.execute("DELETE FROM slack_link_codes WHERE user_id = $1", &[&s.user.id]).await?;
    Ok(json!({ "ok": true }))
}

async fn unlink(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<Csrf>) -> Response {
    reply(unlink_body(&st, s, req).await)
}

#[derive(Deserialize)]
struct DailyRequest {
    on: bool,
    csrf: String,
}

async fn daily_body(st: &St, s: Option<Session>, req: DailyRequest) -> Res<Value> {
    let s = checked(s, &req.csrf)?;
    let changed = st
        .pool
        .get()
        .await?
        .execute("UPDATE slack_links SET daily = $2, daily_tries = 0 WHERE user_id = $1", &[&s.user.id, &req.on])
        .await?;
    if changed == 0 {
        return Err(err(StatusCode::CONFLICT, "Link your Slack account first."));
    }
    Ok(json!({ "ok": true }))
}

async fn daily(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<DailyRequest>) -> Response {
    reply(daily_body(&st, s, req).await)
}

/// Only the person who typed the command sees it.
fn private(text: impl Into<String>) -> Response {
    Json(json!({ "response_type": "ephemeral", "text": text.into() })).into_response()
}

const HELP: &str = "`/parallax` shows today's counted time and goals. `/parallax daily on` or `off` sets an evening summary. `/parallax unlink` removes the link.";
const NOT_LINKED: &str = "This Slack account isn't linked. In the Parallax dashboard open Settings → Slack, make a code, then type `/parallax link CODE`.";

struct Who {
    team: String,
    user: String,
}

async fn link(st: &St, who: &Who, code: &str) -> Res<Response> {
    if limits::check(st, Bucket::SlackLink, &format!("{}/{}", who.team, who.user)).is_err() {
        return Ok(private("Too many tries. Wait a few minutes."));
    }
    let code: String = code.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect();
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let found = tx
        .query_opt("DELETE FROM slack_link_codes WHERE code_hash = $1 AND expires_at > now() RETURNING user_id", &[&hash(&code)])
        .await?;
    let Some(row) = found else {
        return Ok(private("That code is wrong or has run out. Make a new one in Settings → Slack."));
    };
    let user_id: i64 = row.get(0);
    // One link each way: the newest wins.
    tx.execute(
        "DELETE FROM slack_links WHERE user_id = $1 OR (team_id = $2 AND slack_user_id = $3)",
        &[&user_id, &who.team, &who.user],
    )
    .await?;
    tx.execute("INSERT INTO slack_links (user_id, team_id, slack_user_id) VALUES ($1, $2, $3)", &[&user_id, &who.team, &who.user])
        .await?;
    let name: String = tx.query_one("SELECT username FROM users WHERE id = $1", &[&user_id]).await?.get(0);
    tx.commit().await?;
    Ok(private(format!("Linked to the Parallax account @{name}. {HELP}")))
}

async fn answer(st: &St, who: Who, text: &str) -> Res<Response> {
    let mut words = text.split_whitespace();
    let first = words.next().unwrap_or("today").to_ascii_lowercase();
    if first == "link" {
        return link(st, &who, &words.collect::<String>()).await;
    }
    let c = st.pool.get().await?;
    let found = c
        .query_opt(
            "SELECT l.user_id, u.timezone FROM slack_links l JOIN users u ON u.id = l.user_id
             WHERE l.team_id = $1 AND l.slack_user_id = $2 AND u.trust <> 'banned'",
            &[&who.team, &who.user],
        )
        .await?;
    let Some(row) = found else { return Ok(private(NOT_LINKED)) };
    let (user_id, zone): (i64, String) = (row.get(0), row.get(1));
    Ok(match (first.as_str(), words.next()) {
        ("today", None) => {
            drop(c);
            let tz: Tz = zone.parse().unwrap_or(chrono_tz::UTC);
            private(slack::summary(st, user_id, tz, now()).await?.0)
        }
        ("daily", Some(state @ ("on" | "off"))) => {
            c.execute("UPDATE slack_links SET daily = $2, daily_tries = 0 WHERE user_id = $1", &[&user_id, &(state == "on")]).await?;
            private(match state {
                "on" => format!("You'll get a summary here after {SUMMARY_HOUR}:00 on days with counted time."),
                _ => "The evening summary is off.".into(),
            })
        }
        ("unlink", None) => {
            c.execute("DELETE FROM slack_links WHERE user_id = $1", &[&user_id]).await?;
            private("Unlinked.")
        }
        _ => private(HELP),
    })
}

/// `POST /api/slack/command`: no session and no origin check; the signature is what lets it in.
pub async fn command(State(st): State<St>, headers: HeaderMap, body: Bytes) -> Response {
    let Some(config) = &st.config.slack else { return StatusCode::NOT_FOUND.into_response() };
    let header = |name: &str| headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or("");
    let given = header("x-slack-signature");
    if !slack::verify(&config.signing_secret, header("x-slack-request-timestamp"), &body, given, now()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    // The body is a form; reading it as a query string decodes it the same way.
    let Some(form) = std::str::from_utf8(&body).ok().and_then(|b| Url::parse(&format!("http://localhost/?{b}")).ok()) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let field = |name: &str| form.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned()).unwrap_or_default();
    if field("ssl_check") == "1" {
        return StatusCode::OK.into_response();
    }
    let who = Who { team: field("team_id"), user: field("user_id") };
    let ok = |s: &str| !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_alphanumeric());
    if !ok(&who.team) || !ok(&who.user) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let fresh: Res<bool> = async {
        let c = st.pool.get().await?;
        c.execute("DELETE FROM slack_seen WHERE at < now() - interval '15 minutes'", &[]).await?;
        Ok(c.execute("INSERT INTO slack_seen (signature) VALUES ($1) ON CONFLICT DO NOTHING", &[&given]).await? == 1)
    }
    .await;
    match fresh {
        Ok(true) => {}
        Ok(false) => return StatusCode::UNAUTHORIZED.into_response(),
        Err(e) => return e.into_response(),
    }
    if limits::check(&st, Bucket::SlackCommand, &format!("{}/{}", who.team, who.user)).is_err() {
        return private("Too many requests. Try again in a minute.");
    }
    answer(&st, who, &field("text")).await.unwrap_or_else(|_| private("Something went wrong. Try again."))
}

//! A person's own Hackatime account. Formats follow github.com/hackclub/hackatime: `GET .../summaries` for totals by
//! day and project, `POST .../heartbeats.bulk` to send, the key as a bearer token. What is imported is shown beside
//! Parallax time and never counted. Sending is off until turned on, and sends a project name, times and a language,
//! nothing else.
//!
//! Hackatime adds up the gaps between heartbeats, each worth at most two minutes. So the first heartbeat after a break
//! is put two minutes into the stretch, standing for those minutes, and Hackatime's sum comes to the time sent. A
//! stretch too short for that is left out: it can come out under, not over.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use anyhow::Result;
use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, CONTENT_TYPE};
use reqwest::{Method, Url};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::time::MissedTickBehavior;

use crate::api::stats::carved;
use crate::credit::local_day;
use crate::outbound;
use crate::St;

pub const DEFAULT_URL: &str = "https://hackatime.hackclub.com";
/// Hackatime's limit on how much one gap between heartbeats is worth.
const GAP: f64 = 120.0;
const STEP: f64 = 110.0;
/// Time younger than this is left for later: uploads may still change it.
pub const SETTLE: f64 = 900.0;
/// How far back a pass looks for time not sent yet.
const LOOKBACK: f64 = 7.0 * 86_400.0;
/// Hackatime takes at most 100 heartbeats in one request.
const BATCH: usize = 100;
const MAX_REQUESTS_PER_PASS: usize = 20;
const BACKOFF_SECS: [i64; 5] = [60, 300, 1_800, 7_200, 21_600];
const MAX_ANSWER: usize = 8 * 1024 * 1024;
const TICK: Duration = Duration::from_secs(60);
pub const IMPORT_DAYS: u64 = 365;
pub const UNNAMED: &str = "Other";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failed {
    /// Hackatime does not accept the key, or has locked the account.
    Refused,
    /// Worth another try later. A word, never the answer.
    Later(&'static str),
}

/// One request to Hackatime with the person's key, through the same address checks as a webhook.
pub async fn call(st: &St, key: &str, method: Method, path: &str, body: Option<&Value>) -> Result<Value, Failed> {
    let url = Url::parse(&format!("{}{path}", st.config.hackatime_url)).map_err(|_| Failed::Later("bad-url"))?;
    let mut auth = HeaderValue::from_str(&format!("Bearer {key}")).map_err(|_| Failed::Refused)?;
    auth.set_sensitive(true);
    let mut headers = HeaderMap::new();
    headers.insert(AUTHORIZATION, auth);
    headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    let body = body.map(|b| serde_json::to_vec(b).unwrap_or_default()).unwrap_or_default();
    let (status, answer) = outbound::exchange(&url, method, headers, body, MAX_ANSWER, st.config.test_mode())
        .await
        .map_err(Failed::Later)?;
    match status {
        200..=299 => serde_json::from_slice(&answer).map_err(|_| Failed::Later("answer")),
        401 | 403 => Err(Failed::Refused),
        429 => Err(Failed::Later("rate-limited")),
        _ => Err(Failed::Later("http")),
    }
}

/// Totals by day and project, from the answer of `summaries`.
pub fn totals(answer: &Value) -> Option<BTreeMap<(NaiveDate, String), f64>> {
    let mut out = BTreeMap::new();
    for day in answer["data"].as_array()? {
        let date: NaiveDate = day["range"]["date"].as_str()?.parse().ok()?;
        for p in day["projects"].as_array()? {
            let secs = p["total_seconds"].as_f64().filter(|s| (0.0..=90_000.0).contains(s))?;
            // A project with a single heartbeat that day has no time.
            if secs == 0.0 {
                continue;
            }
            *out.entry((date, short(p["name"].as_str()?))).or_default() += secs;
        }
    }
    Some(out)
}

fn short(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).take(200).collect();
    if name.is_empty() { UNNAMED.into() } else { name }
}

/// The file Hackatime mails on export (unzipped). Only the times and project names are read.
#[derive(Deserialize)]
pub struct Export {
    heartbeats: Vec<Beat>,
}

#[derive(Deserialize)]
struct Beat {
    time: String,
    #[serde(default)]
    project: Option<String>,
}

/// Totals by local day and project, worked out as Hackatime's daily summaries are: each gap up to two minutes goes to
/// the heartbeat that opens it, within its day.
pub fn export_totals(export: Export, tz: Tz) -> Option<BTreeMap<(NaiveDate, String), f64>> {
    let mut beats = Vec::with_capacity(export.heartbeats.len());
    for beat in export.heartbeats {
        let at = DateTime::parse_from_rfc3339(&beat.time).ok()?.timestamp_millis() as f64 / 1000.0;
        if (1e9..4e9).contains(&at) {
            beats.push((at, short(beat.project.as_deref().unwrap_or(""))));
        }
    }
    beats.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = BTreeMap::new();
    for pair in beats.windows(2) {
        let day = local_day(tz, pair[0].0);
        let secs = (pair[1].0 - pair[0].0).min(GAP);
        if secs > 0.0 && local_day(tz, pair[1].0) == day {
            *out.entry((day, pair[0].1.clone())).or_default() += secs;
        }
    }
    Some(out)
}

/// A piece of counted time to send.
#[derive(Debug, Clone, PartialEq)]
pub struct Stretch {
    pub start: f64,
    pub end: f64,
    /// Empty for time in no project.
    pub project: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Heartbeat {
    pub at: f64,
    /// The time from here to `at` is what this heartbeat stands for.
    pub from: f64,
    pub project: String,
}

/// The heartbeats for `stretches` (in order, not overlapping) that are not inside `sent` (in order, not overlapping).
pub fn heartbeats(stretches: &[Stretch], sent: &[(f64, f64)]) -> Vec<Heartbeat> {
    const TOUCH: f64 = 1.0;
    let mut open: Vec<Stretch> = Vec::new();
    for s in stretches {
        let mut start = s.start;
        for &(a, b) in sent.iter().filter(|&&(a, b)| b > s.start && a < s.end) {
            if a - start > 0.0 {
                open.push(Stretch { start, end: a, project: s.project.clone() });
            }
            start = start.max(b);
        }
        if s.end - start > 0.0 {
            open.push(Stretch { start, end: s.end, project: s.project.clone() });
        }
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < open.len() {
        // A run: pieces that follow each other without a break.
        let mut j = i + 1;
        while j < open.len() && open[j].start - open[j - 1].end <= TOUCH {
            j += 1;
        }
        let (start, end) = (open[i].start, open[j - 1].end);
        // Carrying on from time already sent, its last heartbeat is right there.
        let carried = sent.iter().any(|&(_, b)| (start - b).abs() <= TOUCH);
        let mut covered = start;
        if carried || end - start >= GAP {
            let first = if carried { start } else { start + GAP };
            for piece in &open[i..j] {
                let mut at = first.max(piece.start);
                if at > piece.end {
                    continue;
                }
                if at <= covered {
                    at = (covered + STEP).min(piece.end);
                }
                loop {
                    out.push(Heartbeat { at, from: covered, project: piece.project.clone() });
                    covered = at;
                    if at >= piece.end {
                        break;
                    }
                    at = (at + STEP).min(piece.end);
                }
            }
        }
        i = j;
    }
    out
}

fn beat_json(b: &Heartbeat, language: Option<&str>) -> Value {
    let mut out = json!({
        "time": (b.at * 1000.0).round() / 1000.0,
        // Hackatime needs something here; no file is named.
        "entity": "parallax", "type": "app", "category": "coding", "is_write": false,
        "editor": "parallax", "user_agent": concat!("parallax-sync/", env!("CARGO_PKG_VERSION")),
    });
    if !b.project.is_empty() {
        out["project"] = b.project.clone().into();
    }
    if let Some(language) = language {
        out["language"] = language.into();
    }
    out
}

/// Whether every heartbeat in a bulk answer was taken.
fn all_taken(answer: &Value) -> bool {
    answer["responses"].as_array().is_some_and(|r| r.iter().all(|item| item[1].as_i64().is_some_and(|s| (200..300).contains(&s))))
}

struct Sender {
    user_id: i64,
    key: String,
    since: f64,
    attempts: i32,
}

/// The lease covers a whole pass for one person.
const CLAIM: &str = "UPDATE hackatime_accounts h SET leased_until = now() + interval '10 minutes'
    FROM (SELECT a.user_id FROM hackatime_accounts a JOIN users u ON u.id = a.user_id
          WHERE a.send AND u.trust <> 'banned' AND a.next_attempt_at <= now()
            AND (a.leased_until IS NULL OR a.leased_until < now())
          ORDER BY a.next_attempt_at LIMIT 10 FOR UPDATE OF a SKIP LOCKED) due
    WHERE h.user_id = due.user_id
    RETURNING h.user_id, h.api_key, h.send_since, h.attempts";

/// Sends what is due. `now` is a parameter so tests can pick the time. Returns how many heartbeats were taken.
pub async fn send_due(st: &St, now: f64) -> Result<usize> {
    let rows = st.pool.get().await?.query(CLAIM, &[]).await?;
    let mut taken = 0;
    for row in rows {
        let who = Sender { user_id: row.get(0), key: row.get(1), since: row.get::<_, Option<f64>>(2).unwrap_or(now), attempts: row.get(3) };
        match send_one(st, &who, now).await {
            Ok(n) => taken += n,
            Err(e) => tracing::warn!(user = who.user_id, error = format!("{e:#}"), "sending to Hackatime failed"),
        }
    }
    Ok(taken)
}

async fn send_one(st: &St, who: &Sender, now: f64) -> Result<usize> {
    let (lo, hi) = (who.since.max(now - LOOKBACK), now - SETTLE);
    let c = st.pool.get().await?;
    let sent: Vec<(f64, f64)> = c
        .query("SELECT start_ts, end_ts FROM hackatime_sent WHERE user_id = $1 AND end_ts >= $2 ORDER BY start_ts", &[&who.user_id, &(lo - 1.0)])
        .await?
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    let hidden: Vec<String> = c
        .query(
            "SELECT DISTINCT COALESCE(a.canonical, p.id) FROM projects p
             LEFT JOIN project_aliases a ON a.user_id = p.user_id AND a.alias = p.id WHERE p.user_id = $1 AND p.hidden",
            &[&who.user_id],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    let mut spans = if hi > lo { carved(&**c, who.user_id, lo, hi).await.map_err(|e| anyhow::anyhow!("reading time failed: {}", e.status))? } else { Vec::new() };
    spans.retain(|s| s.class != "agent");
    spans.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut stretches: Vec<Stretch> = Vec::new();
    for s in spans {
        let (start, end, project) = (s.start.max(lo), s.end.min(hi), s.project.unwrap_or_default());
        // A hidden project's name goes nowhere, Hackatime included.
        if end <= start || hidden.contains(&project) {
            continue;
        }
        match stretches.last_mut() {
            Some(last) if last.project == project && start - last.end <= 0.5 => last.end = last.end.max(end),
            _ => stretches.push(Stretch { start, end, project }),
        }
    }
    let beats = heartbeats(&stretches, &sent);
    // What an editor plugin said the language was, for the minutes a heartbeat stands for.
    let mut languages: HashMap<usize, String> = HashMap::new();
    if !beats.is_empty() {
        let known = c
            .query(
                "SELECT time, project, language FROM heartbeats WHERE user_id = $1 AND time >= $2 AND time <= $3
                 AND language IS NOT NULL AND language <> '' ORDER BY time",
                &[&who.user_id, &(lo - GAP), &hi],
            )
            .await?;
        let known: Vec<(f64, Option<String>, String)> = known.iter().map(|r| (r.get(0), r.get(1), r.get(2))).collect();
        for (i, b) in beats.iter().enumerate() {
            let from = known.partition_point(|k| k.0 < b.from - GAP);
            let found = known[from..].iter().take_while(|k| k.0 <= b.at).filter(|k| k.1.as_deref() == Some(b.project.as_str())).last();
            if let Some(k) = found {
                languages.insert(i, k.2.clone());
            }
        }
    }
    drop(c);

    let mut taken = 0;
    for (n, batch) in beats.chunks(BATCH).take(MAX_REQUESTS_PER_PASS).enumerate() {
        // Turned off, or the key changed, while this pass was under way: stop.
        let still = st
            .pool
            .get()
            .await?
            .query_opt("SELECT 1 FROM hackatime_accounts WHERE user_id = $1 AND send AND api_key = $2", &[&who.user_id, &who.key])
            .await?;
        if still.is_none() {
            break;
        }
        let body = Value::Array(batch.iter().enumerate().map(|(i, b)| beat_json(b, languages.get(&(n * BATCH + i)).map(String::as_str))).collect());
        let outcome = call(st, &who.key, Method::POST, "/api/hackatime/v1/users/current/heartbeats.bulk", Some(&body)).await;
        let outcome = outcome.and_then(|answer| all_taken(&answer).then_some(()).ok_or(Failed::Later("rejected")));
        match outcome {
            Ok(()) => {
                record(st, who.user_id, batch).await?;
                taken += batch.len();
            }
            Err(failed) => {
                fail(st, who, failed).await?;
                return Ok(taken);
            }
        }
    }
    let c = st.pool.get().await?;
    c.execute(
        "UPDATE hackatime_accounts SET leased_until = NULL, attempts = 0, last_error = NULL,
             last_sent_at = CASE WHEN $2 THEN now() ELSE last_sent_at END WHERE user_id = $1 AND api_key = $3",
        &[&who.user_id, &(taken > 0), &who.key],
    )
    .await?;
    c.execute("DELETE FROM hackatime_sent WHERE user_id = $1 AND end_ts < $2", &[&who.user_id, &(now - LOOKBACK - 86_400.0)]).await?;
    Ok(taken)
}

async fn record(st: &St, user_id: i64, batch: &[Heartbeat]) -> Result<()> {
    let mut spans: Vec<(f64, f64)> = Vec::new();
    for b in batch {
        match spans.last_mut() {
            Some(last) if b.from - last.1 <= 1.0 => last.1 = b.at,
            _ => spans.push((b.from, b.at)),
        }
    }
    let c = st.pool.get().await?;
    for (start, end) in spans {
        c.execute("INSERT INTO hackatime_sent (user_id, start_ts, end_ts) VALUES ($1, $2, $3)", &[&user_id, &start, &end]).await?;
    }
    Ok(())
}

async fn fail(st: &St, who: &Sender, failed: Failed) -> Result<()> {
    let c = st.pool.get().await?;
    match failed {
        Failed::Refused => {
            c.execute(
                "UPDATE hackatime_accounts SET send = FALSE, leased_until = NULL, last_error = 'refused',
                     stopped_reason = 'Hackatime no longer accepts this key. Save a current key and turn sending on again.'
                 WHERE user_id = $1 AND api_key = $2",
                &[&who.user_id, &who.key],
            )
            .await?;
        }
        Failed::Later(label) => {
            let wait = BACKOFF_SECS[(who.attempts.max(0) as usize).min(BACKOFF_SECS.len() - 1)] as f64;
            c.execute(
                "UPDATE hackatime_accounts SET leased_until = NULL, attempts = attempts + 1, last_error = $2,
                     next_attempt_at = now() + make_interval(secs => $3) WHERE user_id = $1 AND api_key = $4",
                &[&who.user_id, &label, &wait, &who.key],
            )
            .await?;
        }
    }
    Ok(())
}

pub async fn run(st: St) {
    let mut tick = tokio::time::interval(TICK);
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        tick.tick().await;
        if let Err(e) = send_due(&st, Utc::now().timestamp() as f64).await {
            tracing::warn!(error = format!("{e:#}"), "the Hackatime pass failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(start: f64, end: f64, project: &str) -> Stretch {
        Stretch { start, end, project: project.into() }
    }

    /// Hackatime's sum over everything sent so far.
    fn counted(beats: &[Heartbeat]) -> f64 {
        beats.windows(2).map(|w| (w[1].at - w[0].at).min(GAP)).sum()
    }

    #[test]
    fn hackatime_adds_the_heartbeats_up_to_the_time_sent() {
        // A heartbeat before, so that the first gap is there to be counted, as it is after any earlier work.
        let before = Heartbeat { at: 0.0, from: 0.0, project: "p".into() };
        let stretches = [s(1000.0, 1600.0, "a"), s(1600.0, 1630.0, "b"), s(1700.0, 2000.0, "a"), s(5000.0, 5100.0, "a"), s(9000.0, 9120.0, "c")];
        let beats = heartbeats(&stretches, &[]);
        let all: Vec<Heartbeat> = std::iter::once(before).chain(beats.clone()).collect();
        // The 100 second stretch is too short to stand on its own.
        assert_eq!(counted(&all), 600.0 + 30.0 + 300.0 + 120.0);
        assert!(beats.windows(2).all(|w| w[1].at > w[0].at));
        assert!(beats.iter().all(|b| b.at >= 1120.0 && !(5000.0..=5100.0).contains(&b.at)));
    }

    #[test]
    fn what_was_sent_is_not_sent_again_and_a_stretch_that_grew_carries_on() {
        let first = heartbeats(&[s(1000.0, 1600.0, "a")], &[]);
        let sent = [(1000.0, 1600.0)];
        assert!(heartbeats(&[s(1000.0, 1600.0, "a")], &sent).is_empty());
        let more = heartbeats(&[s(1000.0, 1660.0, "a")], &sent);
        assert!(more.iter().all(|b| b.at > 1600.0));
        let all: Vec<Heartbeat> = std::iter::once(Heartbeat { at: 0.0, from: 0.0, project: "p".into() }).chain(first).chain(more).collect();
        assert_eq!(counted(&all), 660.0);
    }

    #[test]
    fn an_export_is_added_up_by_day_and_project_as_hackatime_does() {
        let export: Export = serde_json::from_value(json!({ "export_info": {}, "heartbeats": [
            { "time": "2026-12-01T10:00:00Z", "project": "a", "entity": "secret.rs" },
            { "time": "2026-12-01T10:01:00Z", "project": "b" },
            { "time": "2026-12-01T11:00:00Z", "project": null },
            { "time": "2026-12-01T23:59:00Z", "project": "a" },
            { "time": "2026-12-02T00:00:30Z", "project": "a" },
        ]})).unwrap();
        let got = export_totals(export, chrono_tz::UTC).unwrap();
        let day: NaiveDate = "2026-12-01".parse().unwrap();
        assert_eq!(got.get(&(day, "a".into())), Some(&60.0));
        assert_eq!(got.get(&(day, "b".into())), Some(&120.0));
        assert_eq!(got.get(&(day, UNNAMED.into())), Some(&120.0));
        assert_eq!(got.len(), 3, "nothing crosses midnight");
    }

    #[test]
    fn a_heartbeat_names_the_project_and_nothing_about_files() {
        let out = beat_json(&Heartbeat { at: 1.5, from: 0.0, project: "ada/game".into() }, Some("Rust"));
        let keys: Vec<&str> = out.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, ["category", "editor", "entity", "is_write", "language", "project", "time", "type", "user_agent"]);
        assert_eq!(out["entity"], "parallax");
    }
}

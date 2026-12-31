//! Signed webhooks for a few account events. An event is written to `webhook_deliveries` in the transaction that caused
//! it, so a delivery exists exactly when the change committed. Nothing is sent from a request: `run` claims pending
//! deliveries with a lease (rows locked with SKIP LOCKED, so several servers can share the table), resolves and pins
//! the target (outbound.rs), signs the body, and retries with backoff. The day summary is queued the same way, once per
//! endpoint per local day.
//!
//! Each request carries `Parallax-Signature-V2: v2=<hex>`, the HMAC-SHA256 of `v2.<Parallax-Delivery>.<Parallax-Timestamp>.<raw
//! body>` with the endpoint's secret, plus `Parallax-Event`. The older `Parallax-Signature: v1=<hex>` (no delivery id, so it
//! can't stop a replay under a new id) is still sent for receivers that check it. The README says how to check them.

use std::time::Duration;

use anyhow::Result;
use chrono::{DateTime, NaiveDate, SecondsFormat, Timelike, Utc};
use chrono_tz::Tz;
use futures_util::stream::{self, StreamExt};
use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE};
use ring::hmac;
use serde_json::{json, Value};
use tokio::time::MissedTickBehavior;
use tokio_postgres::Transaction;

use crate::outbound;
use crate::St;

pub const EVENTS: [&str; 3] = ["device.connected", "device.retired", "day.summary"];
/// What a program's endpoints are sent: every one of them gets every one.
pub const PROGRAM_EVENTS: [&str; 3] = ["submission.decided", "submission.reopened", "submission.closed"];
pub const TEST_EVENT: &str = "webhook.test";
pub const MAX_ENDPOINTS: i64 = 3;
/// Events waiting for one endpoint. An endpoint that can't be reached is switched off long before this fills.
const MAX_PENDING: i64 = 200;
const MAX_ATTEMPTS: i32 = 6;
/// The wait after each failed attempt, in seconds. Attempts past the list wait for the last entry.
const BACKOFF_SECS: [i64; 5] = [60, 300, 1_800, 7_200, 21_600];
/// Consecutive failed attempts before an endpoint is switched off. The owner can delete it and add it again.
const AUTO_DISABLE_AFTER: i32 = 10;
/// Local hour after which a day's summary is sent, so the day's uploads have mostly arrived.
const SUMMARY_HOUR: u32 = 6;
const BATCH: i64 = 20;
const CONCURRENCY: usize = 4;
const TICK: Duration = Duration::from_secs(15);
const SUMMARY_TICK: Duration = Duration::from_secs(300);

/// The lease covers the longest attempt (lookup plus a 10 s request) with room to spare.
const CLAIM: &str = "WITH due AS (
        SELECT d.id FROM webhook_deliveries d
        JOIN webhook_endpoints e ON e.id = d.endpoint_id
        LEFT JOIN users u ON u.id = e.user_id
        WHERE d.state = 'pending' AND d.next_attempt_at <= now()
          AND (d.leased_until IS NULL OR d.leased_until < now())
          AND e.disabled_at IS NULL AND u.trust IS DISTINCT FROM 'banned'
        ORDER BY d.next_attempt_at
        LIMIT $1
        FOR UPDATE OF d SKIP LOCKED
    ), claimed AS (
        UPDATE webhook_deliveries d
        SET leased_until = now() + interval '120 seconds', attempts = d.attempts + 1
        FROM due WHERE d.id = due.id
        RETURNING d.id, d.endpoint_id, d.payload, d.attempts
    )
    SELECT c.id, c.endpoint_id, c.payload, c.attempts, e.url, e.secret, e.program_id IS NOT NULL
    FROM claimed c JOIN webhook_endpoints e ON e.id = c.endpoint_id";

/// The body every receiver gets: the event name, when it happened, and its data. Never the secret or the URL.
pub fn envelope(event: &str, data: Value) -> Value {
    json!({
        "event": event,
        "created_at": Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
        "data": data,
    })
}

/// Queues an event for each of the user's endpoints subscribed to it. Call it inside the transaction that caused the event.
pub async fn queue_for_user(tx: &Transaction<'_>, user_id: i64, event: &str, data: Value) -> Result<u64> {
    let queued = tx
        .execute(
            "INSERT INTO webhook_deliveries (endpoint_id, event, payload)
             SELECT e.id, $2::text, $3::jsonb FROM webhook_endpoints e
             WHERE e.user_id = $1 AND $2::text = ANY(e.events) AND e.disabled_at IS NULL
               AND (SELECT count(*) FROM webhook_deliveries d WHERE d.endpoint_id = e.id AND d.state = 'pending') < $4",
            &[&user_id, &event, &envelope(event, data), &MAX_PENDING],
        )
        .await?;
    Ok(queued)
}

/// Queues one event for one of the user's endpoints. Returns false when the endpoint is missing, switched off, or full.
pub async fn queue_for_endpoint(tx: &Transaction<'_>, user_id: i64, endpoint_id: i64, event: &str, data: Value) -> Result<bool> {
    let queued = tx
        .execute(
            "INSERT INTO webhook_deliveries (endpoint_id, event, payload)
             SELECT e.id, $3::text, $4::jsonb FROM webhook_endpoints e
             WHERE e.id = $2 AND e.user_id = $1 AND e.disabled_at IS NULL
               AND (SELECT count(*) FROM webhook_deliveries d WHERE d.endpoint_id = e.id AND d.state = 'pending') < $5",
            &[&user_id, &endpoint_id, &event, &envelope(event, data), &MAX_PENDING],
        )
        .await?;
    Ok(queued == 1)
}

/// Queues an event about a submission for each of the program's endpoints, in the transaction that caused it.
pub async fn queue_for_program(tx: &Transaction<'_>, program_id: i64, submission_id: i64, event: &str, data: Value) -> Result<u64> {
    let queued = tx
        .execute(
            "INSERT INTO webhook_deliveries (endpoint_id, event, payload, submission_id)
             SELECT e.id, $2::text, $3::jsonb, $5 FROM webhook_endpoints e
             WHERE e.program_id = $1 AND $2::text = ANY(e.events) AND e.disabled_at IS NULL
               AND (SELECT count(*) FROM webhook_deliveries d WHERE d.endpoint_id = e.id AND d.state = 'pending') < $4",
            &[&program_id, &event, &envelope(event, data), &MAX_PENDING, &submission_id],
        )
        .await?;
    Ok(queued)
}

/// `Parallax-Signature` for one delivery: `v1=` and the lowercase hex HMAC-SHA256 of `<timestamp>.<body>`.
pub fn signature(secret: &str, timestamp: i64, body: &[u8]) -> String {
    let ts = timestamp.to_string();
    format!("v1={}", mac(secret.as_bytes(), &[ts.as_bytes(), &b"."[..], body]))
}

/// `Parallax-Signature-V2`: binds the delivery id, so a captured request can't pass as a new delivery.
pub fn signature_v2(secret: &str, delivery: i64, timestamp: i64, body: &[u8]) -> String {
    let head = format!("v2.{delivery}.{timestamp}.");
    format!("v2={}", mac(secret.as_bytes(), &[head.as_bytes(), body]))
}

fn mac(key: &[u8], parts: &[&[u8]]) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA256, key);
    let mut ctx = hmac::Context::with_key(&key);
    for part in parts {
        ctx.update(part);
    }
    ctx.sign().as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

struct Claimed {
    id: i64,
    endpoint_id: i64,
    payload: Value,
    attempts: i32,
    url: String,
    secret: String,
    program: bool,
}

/// Sends every delivery that is due now, a few at a time. Returns how many were claimed.
pub async fn deliver_due(st: &St) -> Result<usize> {
    // Removing an app happens in several places and by running out, so it is looked for here and not at each of them.
    if let Err(e) = crate::submissions::announce_closed(st).await {
        tracing::warn!(error = format!("{e:#}"), "looking for removed programs failed");
    }
    let rows = st.pool.get().await?.query(CLAIM, &[&BATCH]).await?;
    let jobs: Vec<Claimed> = rows
        .iter()
        .map(|r| Claimed {
            id: r.get(0),
            endpoint_id: r.get(1),
            payload: r.get(2),
            attempts: r.get(3),
            url: r.get(4),
            secret: r.get(5),
            program: r.get(6),
        })
        .collect();
    let claimed = jobs.len();
    stream::iter(jobs).for_each_concurrent(CONCURRENCY, |job| attempt(st, job)).await;
    Ok(claimed)
}

async fn attempt(st: &St, job: Claimed) {
    let outcome = match send(st, &job).await {
        Ok(status) if (200..300).contains(&status) => record_success(st, &job, status).await,
        Ok(status) => record_failure(st, &job, Some(status), "http", true).await,
        Err((label, retryable)) => record_failure(st, &job, None, label, retryable).await,
    };
    if let Err(e) = outcome {
        tracing::warn!(delivery = job.id, error = format!("{e:#}"), "recording a webhook delivery failed");
    }
}

/// One attempt. The error is a label and whether another attempt could help. Addresses are checked again here, because
/// DNS can change after registration.
async fn send(st: &St, job: &Claimed) -> std::result::Result<u16, (&'static str, bool)> {
    let local = outbound::parse_local_target(&job.url).filter(|_| job.program && st.config.local_webhooks);
    let (url, ip) = match local {
        Some(url) => (url, None),
        None => {
            let url = outbound::parse_target(&job.url).map_err(|r| (r.label(), false))?;
            let host = url.host_str().unwrap_or_default();
            let ip = outbound::public_address(host).await.map_err(|r| (r.label(), r.retryable()))?;
            (url, Some(ip))
        }
    };
    let body = serde_json::to_vec(&job.payload).map_err(|_| ("encode", false))?;
    let timestamp = Utc::now().timestamp();
    let headers = request_headers(job, timestamp, &body).ok_or(("headers", false))?;
    let sent = match ip {
        Some(ip) => outbound::post_pinned(&url, ip, headers, body).await,
        None => outbound::post_local(&url, headers, body).await,
    };
    sent.map_err(|label| (label, true))
}

fn request_headers(job: &Claimed, timestamp: i64, body: &[u8]) -> Option<HeaderMap> {
    let event = job.payload.get("event")?.as_str()?;
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers.insert("parallax-event", HeaderValue::from_str(event).ok()?);
    headers.insert("parallax-delivery", HeaderValue::from_str(&job.id.to_string()).ok()?);
    headers.insert("parallax-timestamp", HeaderValue::from_str(&timestamp.to_string()).ok()?);
    headers.insert("parallax-signature", HeaderValue::from_str(&signature(&job.secret, timestamp, body)).ok()?);
    headers.insert("parallax-signature-v2", HeaderValue::from_str(&signature_v2(&job.secret, job.id, timestamp, body)).ok()?);
    Some(headers)
}

async fn record_success(st: &St, job: &Claimed, status: u16) -> Result<()> {
    let c = st.pool.get().await?;
    let status = i32::from(status);
    c.execute(
        "UPDATE webhook_deliveries SET state = 'sent', leased_until = NULL, last_status = $2, last_error = NULL, finished_at = now()
         WHERE id = $1",
        &[&job.id, &status],
    )
    .await?;
    c.execute(
        "UPDATE webhook_endpoints SET failure_streak = 0, last_status = $2, last_attempt_at = now() WHERE id = $1",
        &[&job.endpoint_id, &status],
    )
    .await?;
    Ok(())
}

async fn record_failure(st: &St, job: &Claimed, status: Option<u16>, label: &str, retryable: bool) -> Result<()> {
    let c = st.pool.get().await?;
    let status = status.map(i32::from);
    if retryable && job.attempts < MAX_ATTEMPTS {
        let index = (job.attempts.max(1) as usize - 1).min(BACKOFF_SECS.len() - 1);
        let wait = BACKOFF_SECS[index] as f64;
        c.execute(
            "UPDATE webhook_deliveries SET leased_until = NULL, next_attempt_at = now() + make_interval(secs => $2),
                 last_status = $3, last_error = $4
             WHERE id = $1",
            &[&job.id, &wait, &status, &label],
        )
        .await?;
    } else {
        c.execute(
            "UPDATE webhook_deliveries SET state = 'failed', leased_until = NULL, finished_at = now(), last_status = $2, last_error = $3
             WHERE id = $1",
            &[&job.id, &status, &label],
        )
        .await?;
    }
    let switched_off = c
        .query_opt(
            "UPDATE webhook_endpoints SET failure_streak = failure_streak + 1, last_status = $2, last_attempt_at = now(),
                 disabled_at = CASE WHEN failure_streak + 1 >= $3 THEN COALESCE(disabled_at, now()) ELSE disabled_at END,
                 disabled_reason = CASE WHEN failure_streak + 1 >= $3 THEN COALESCE(disabled_reason, 'too many failed deliveries')
                                        ELSE disabled_reason END
             WHERE id = $1
             RETURNING disabled_at IS NOT NULL",
            &[&job.endpoint_id, &status, &AUTO_DISABLE_AFTER],
        )
        .await?;
    if switched_off.is_some_and(|row| row.get::<_, bool>(0)) {
        c.execute(
            "UPDATE webhook_deliveries SET state = 'dropped', leased_until = NULL, finished_at = now()
             WHERE endpoint_id = $1 AND state = 'pending'",
            &[&job.endpoint_id],
        )
        .await?;
    }
    Ok(())
}

/// Queues yesterday's counted time for each endpoint that asked for day.summary, once the local day has settled.
/// `now` is a parameter so tests can pick the time. Returns how many summaries were queued.
pub async fn day_summaries(st: &St, now: DateTime<Utc>) -> Result<usize> {
    let rows = st
        .pool
        .get()
        .await?
        .query(
            "SELECT e.id, e.user_id, u.timezone, e.last_summary_day
             FROM webhook_endpoints e JOIN users u ON u.id = e.user_id
             WHERE e.disabled_at IS NULL AND 'day.summary' = ANY(e.events) AND u.trust <> 'banned'",
            &[],
        )
        .await?;
    let mut queued = 0;
    for row in rows {
        let (endpoint_id, user_id, zone, last): (i64, i64, String, Option<NaiveDate>) = (row.get(0), row.get(1), row.get(2), row.get(3));
        let tz: Tz = zone.parse().unwrap_or(chrono_tz::UTC);
        let local = now.with_timezone(&tz);
        if local.hour() < SUMMARY_HOUR {
            continue;
        }
        let Some(day) = local.date_naive().pred_opt() else { continue };
        if last.is_some_and(|sent| sent >= day) {
            continue;
        }
        match summarize(st, user_id, endpoint_id, day).await {
            Ok(true) => queued += 1,
            Ok(false) => {}
            Err(e) => tracing::warn!(endpoint = endpoint_id, error = format!("{e:#}"), "queueing a day summary failed"),
        }
    }
    Ok(queued)
}

async fn summarize(st: &St, user_id: i64, endpoint_id: i64, day: NaiveDate) -> Result<bool> {
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // The conditional update is the guard: a second server, or a second pass, finds the day already taken.
    let taken = tx
        .execute(
            "UPDATE webhook_endpoints SET last_summary_day = $2
             WHERE id = $1 AND disabled_at IS NULL AND (last_summary_day IS NULL OR last_summary_day < $2)",
            &[&endpoint_id, &day],
        )
        .await?;
    if taken == 0 {
        return Ok(false);
    }
    // Counted time is every class but agent runtime. Agent runtime is reported beside it and never added to it.
    let totals = tx
        .query_one(
            "SELECT COALESCE(sum(seconds) FILTER (WHERE class <> 'agent'), 0)::float8,
                    COALESCE(sum(seconds) FILTER (WHERE class = 'agent'), 0)::float8
             FROM user_days WHERE user_id = $1 AND day = $2",
            &[&user_id, &day],
        )
        .await?;
    let counted: f64 = totals.get(0);
    let agent: f64 = totals.get(1);
    let data = json!({
        "date": day.to_string(),
        "counted_seconds": counted.round() as i64,
        "agent_seconds": agent.round() as i64,
    });
    let queued = tx
        .execute(
            "INSERT INTO webhook_deliveries (endpoint_id, event, payload)
             SELECT e.id, 'day.summary', $2::jsonb FROM webhook_endpoints e
             WHERE e.id = $1 AND (SELECT count(*) FROM webhook_deliveries d WHERE d.endpoint_id = e.id AND d.state = 'pending') < $3",
            &[&endpoint_id, &envelope("day.summary", data), &MAX_PENDING],
        )
        .await?;
    tx.commit().await?;
    Ok(queued == 1)
}

/// The background loop started by `jobs::spawn`. Every server runs it; the database keeps them from sending the same
/// delivery twice.
pub async fn run(st: St) {
    let mut deliveries = tokio::time::interval(TICK);
    let mut summaries = tokio::time::interval(SUMMARY_TICK);
    deliveries.set_missed_tick_behavior(MissedTickBehavior::Skip);
    summaries.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            _ = deliveries.tick() => {
                if let Err(e) = deliver_due(&st).await {
                    tracing::warn!(error = format!("{e:#}"), "webhook delivery pass failed");
                }
            }
            _ = summaries.tick() => {
                if let Err(e) = day_summaries(&st, Utc::now()).await {
                    tracing::warn!(error = format!("{e:#}"), "webhook day summaries failed");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A widely published HMAC-SHA256 test vector: key "key" and the classic pangram.
    #[test]
    fn hmac_matches_the_published_vector() {
        assert_eq!(
            mac(b"key", &[&b"The quick brown fox jumps over the lazy dog"[..]]),
            "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
        );
    }

    #[test]
    fn signature_covers_the_timestamp_and_the_exact_body() {
        let body = br#"{"event":"device.connected","data":{}}"#;
        let sig = signature("whsec_test", 1_800_000_000, body);
        assert!(sig.starts_with("v1="));
        assert_eq!(sig.len(), 3 + 64);
        // The receiver computes HMAC over "<timestamp>.<body>" with the same secret.
        let expected = mac(b"whsec_test", &[&b"1800000000."[..], &body[..]]);
        assert_eq!(sig, format!("v1={expected}"));
        assert_ne!(sig, signature("whsec_test", 1_800_000_001, body), "a new timestamp changes the signature");
        assert_ne!(sig, signature("whsec_test", 1_800_000_000, br#"{"event":"device.connected","data":{ }}"#), "a changed body changes it");
        assert_ne!(sig, signature("whsec_other", 1_800_000_000, body), "another secret changes it");
    }

    #[test]
    fn v2_also_covers_the_delivery_id() {
        let body = br#"{"event":"device.connected","data":{}}"#;
        let sig = signature_v2("whsec_test", 17, 1_800_000_000, body);
        assert_eq!(sig, format!("v2={}", mac(b"whsec_test", &[&b"v2.17.1800000000."[..], &body[..]])));
        assert_ne!(sig, signature_v2("whsec_test", 18, 1_800_000_000, body), "another id changes it");
    }

    #[test]
    fn envelope_names_the_event_and_carries_its_data_only() {
        let body = envelope("day.summary", json!({ "counted_seconds": 3600 }));
        assert_eq!(body["event"], "day.summary");
        assert_eq!(body["data"]["counted_seconds"], 3600);
        assert!(body["created_at"].as_str().unwrap().ends_with('Z'));
        assert!(body.get("secret").is_none() && body.get("url").is_none());
    }
}

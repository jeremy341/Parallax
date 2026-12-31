//! Receipts for uploads, and what they say about when a chain was written. A reviewer's information only: nothing
//! here changes counted time, trust or whether an upload is taken.

use parallax_core::attest::Receipt;
use parallax_core::{total_secs, union, Interval};
use serde::Serialize;
use serde_json::Value;
use deadpool_postgres::GenericClient;

use crate::api::stats::Span;
use crate::config::Config;
use crate::signals::LATE_UPLOAD;
use crate::util::{now, Res};

/// Records when this batch's events were written, as far as the receipts sealed among them show, and answers with a
/// receipt for it where there is a key. `first_seq` is the sequence number of the first event.
pub async fn record(c: &impl GenericClient, config: &Config, device: i64, first_seq: i64, events: &[Value], head: &str) -> Res<Option<Receipt>> {
    let mut sealed: Option<f64> = c.query_one("SELECT sealed_at FROM devices WHERE id = $1", &[&device]).await?.get(0);
    let received = now();
    // (first index, what the run before the next receipt was written after)
    let mut runs: Vec<(usize, Option<f64>)> = vec![(0, sealed)];
    for (i, v) in events.iter().enumerate() {
        if v.get("kind").and_then(Value::as_str) != Some("receipt") {
            continue;
        }
        let Ok(r) = serde_json::from_value::<Receipt>(v.clone()) else { continue };
        if !config.published_keys().iter().any(|k| k.signed(&r)) {
            continue;
        }
        let at = r.at_ms as f64 / 1000.0;
        // Nothing newer than what is sealed already: a log that repeats one costs no lookups.
        if sealed.is_some_and(|s| at <= s) {
            continue;
        }
        // Signed by this server is not enough: it has to be one issued for this chain.
        let issued = c
            .query_opt(
                "SELECT 1 FROM receipts WHERE device_id = $1 AND nonce = $2 AND events = $3 AND head = $4 AND at_ms = $5",
                &[&device, &r.nonce, &r.events, &r.head, &r.at_ms],
            )
            .await?;
        if issued.is_some() {
            sealed = Some(at);
            runs.push((i, sealed));
        }
    }
    for (n, &(start, not_before)) in runs.iter().enumerate() {
        let end = runs.get(n + 1).map_or(events.len(), |r| r.0);
        if end > start {
            c.execute(
                "INSERT INTO chain_stretches (device_id, first_seq, last_seq, not_before, not_after) VALUES ($1, $2, $3, $4, $5)",
                &[&device, &(first_seq + start as i64), &(first_seq + end as i64 - 1), &not_before, &received],
            )
            .await?;
        }
    }
    c.execute("UPDATE devices SET sealed_at = $2 WHERE id = $1", &[&device, &sealed]).await?;

    let Some(key) = &config.server_key else { return Ok(None) };
    let mut nonce = [0u8; 32];
    getrandom::fill(&mut nonce).map_err(|e| anyhow::anyhow!("random: {e}"))?;
    let nonce: String = nonce.iter().map(|b| format!("{b:02x}")).collect();
    let count = first_seq + events.len() as i64 - 1;
    let r = key.receipt(device, head, count, (received * 1000.0).round() as i64, &nonce);
    c.execute(
        "INSERT INTO receipts (device_id, nonce, events, head, at_ms, key_id, sig) VALUES ($1, $2, $3, $4, $5, $6, $7)",
        &[&device, &r.nonce, &r.events, &r.head, &r.at_ms, &r.key_id, &r.sig],
    )
    .await?;
    Ok(Some(r))
}

/// A run of time whose events were observed live but first got here over `LATE_UPLOAD` later. `sealed` when a receipt
/// from near that time was chained before them, so they were written around then or between then and the upload.
#[derive(Debug, Clone)]
pub struct LateRun {
    pub device_id: i64,
    pub start: f64,
    pub end: f64,
    pub sealed: bool,
    /// Whether this computer has ever sealed a receipt. One that hasn't (an older tracker, a server without a key)
    /// could not have had one, so nothing is said about its missing.
    pub seals: bool,
}

/// The kinds the recorder writes as it sees them. Agent logs and git are read later by design.
const LATE_RUNS: &str = "
    WITH late AS (
        SELECT e.device_id, e.ts, COALESCE(abs(s.not_before - e.ts) <= $4, FALSE) AS sealed
        FROM events e LEFT JOIN LATERAL (
            SELECT not_before, last_seq FROM chain_stretches c WHERE c.device_id = e.device_id AND c.first_seq <= e.seq
            ORDER BY c.first_seq DESC LIMIT 1) s ON s.last_seq >= e.seq
        WHERE e.device_id = ANY($1) AND e.ts >= $2 AND e.ts < $3 AND extract(epoch FROM e.received_at) - e.ts > $4
          AND e.kind IN ('present', 'focus', 'file_save', 'editor_document')),
    marked AS (
        SELECT *, CASE WHEN ts - lag(ts) OVER w <= 600 AND sealed = lag(sealed) OVER w THEN 0 ELSE 1 END AS fresh
        FROM late WINDOW w AS (PARTITION BY device_id ORDER BY ts)),
    runs AS (SELECT *, sum(fresh) OVER (PARTITION BY device_id ORDER BY ts) AS run FROM marked)
    SELECT device_id, min(ts), max(ts), sealed, (SELECT sealed_at IS NOT NULL FROM devices d WHERE d.id = device_id)
    FROM runs GROUP BY device_id, run, sealed ORDER BY 2 LIMIT $5";

pub async fn late_runs(c: &impl tokio_postgres::GenericClient, devices: &[i64], (start, end): Interval) -> Result<Vec<LateRun>, tokio_postgres::Error> {
    let rows = c.query(LATE_RUNS, &[&devices, &start, &end, &LATE_UPLOAD, &50_000i64]).await?;
    // A presence stands for the minute before it.
    Ok(rows.iter().map(|r| LateRun { device_id: r.get(0), start: r.get::<_, f64>(1) - 60.0, end: r.get(2), sealed: r.get(3), seals: r.get(4) }).collect())
}

/// What the receipts say about some counted time. Seconds only, nothing of what was done.
#[derive(Debug, Clone, Default, PartialEq, Serialize, serde::Deserialize)]
pub struct Written {
    pub counted_secs: i64,
    /// First uploaded more than 48 hours after it happened.
    pub uploaded_late_secs: i64,
    /// Of that, on a computer that seals receipts, with none from near that time chained before it.
    pub late_without_receipt_secs: i64,
    /// Whether any computer behind this time has ever sealed a receipt. An older tracker never does.
    pub receipts_in_use: bool,
}

/// `spans` is counted time with the device each stretch came from; only what lies in `within` (sorted, disjoint) is
/// looked at.
pub async fn written(c: &impl tokio_postgres::GenericClient, spans: &[Span], within: &[Interval]) -> Res<Written> {
    let clip = |list: Vec<Interval>, to: &[Interval]| -> Vec<Interval> {
        list.iter().flat_map(|&(s, e)| to.iter().filter_map(move |&(a, b)| (s.max(a) < e.min(b)).then(|| (s.max(a), e.min(b))))).collect()
    };
    let mut devices: Vec<i64> = spans.iter().map(|s| s.device_id).collect();
    devices.sort_unstable();
    devices.dedup();
    let (Some(&(first, _)), Some(&(_, last))) = (within.first(), within.last()) else { return Ok(Written::default()) };
    let runs = late_runs(c, &devices, (first, last + 60.0)).await?;
    let mut all = Vec::new();
    let mut late = Vec::new();
    let mut unsealed = Vec::new();
    for &device in &devices {
        let counted = clip(union(spans.iter().filter(|s| s.device_id == device).map(|s| (s.start, s.end)).collect()), within);
        let of = |only_unsealed: bool| {
            union(runs.iter().filter(|r| r.device_id == device && (!only_unsealed || (r.seals && !r.sealed))).map(|r| (r.start, r.end)).collect())
        };
        late.extend(clip(of(false), &counted));
        unsealed.extend(clip(of(true), &counted));
        all.extend(counted);
    }
    let sealing: bool = c
        .query_one("SELECT EXISTS (SELECT 1 FROM devices WHERE id = ANY($1) AND sealed_at IS NOT NULL)", &[&devices])
        .await?
        .get(0);
    let secs = |v: Vec<Interval>| total_secs(&union(v)).floor() as i64;
    Ok(Written { counted_secs: secs(all), uploaded_late_secs: secs(late), late_without_receipt_secs: secs(unsealed), receipts_in_use: sealing })
}

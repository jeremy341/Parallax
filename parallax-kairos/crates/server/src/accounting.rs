//! One accounting projection for authenticated app reads and explicitly submitted evidence.
//! Call with a repeatable-read transaction when multiple fields must describe the same snapshot.
use std::collections::BTreeMap;

use axum::http::StatusCode;
use deadpool_postgres::GenericClient;
use parallax_core::accounting::{self, Activity, Report};
use parallax_core::event::{Class, Event, Kind};
use serde_json::Value;

use crate::credit::MAX_SPAN;
use crate::util::{err, Res};

const MAX_ROWS: i64 = 500_000;
// Includes the prior pause and focus state; presence itself still looks back at most 60 seconds.
const CONTEXT: f64 = 48.0 * 3600.0;

pub struct Data {
    pub report: Report,
    pub events: BTreeMap<i64, Vec<Event>>,
    pub os: BTreeMap<i64, String>,
}

/// Load and globally carve before applying project/device filters. Project must already be canonical.
/// Unknown is uncredited recorded presence, not all untracked time and not a measure of learning.
pub async fn load(db: &impl GenericClient, user_id: i64, start: f64, end: f64, project: Option<&str>, device: Option<i64>) -> Res<Report> {
    Ok(load_data(db, user_id, start, end, project, device).await?.report)
}

pub async fn load_data(db: &impl GenericClient, user_id: i64, start: f64, end: f64, project: Option<&str>, device: Option<i64>) -> Res<Data> {
    if !start.is_finite() || !end.is_finite() || end < start || end - start > 367.0 * 86400.0 {
        return Err(err(StatusCode::BAD_REQUEST, "accounting range must be finite and no longer than 366 calendar days"));
    }
    let retained_from: f64 = db.query_one("SELECT retained_from FROM users WHERE id=$1", &[&user_id]).await?.get(0);
    let start = start.max(retained_from).min(end);
    let human = activities(db, "spans", user_id, start, end).await?;
    let agent = activities(db, "agent_spans", user_id, start, end).await?;
    let rows = db
        .query(
            "SELECT e.device_id,e.body,COALESCE(a.canonical,e.project) FROM events e
         JOIN devices d ON d.id=e.device_id
         LEFT JOIN project_aliases a ON a.user_id=d.user_id AND a.alias=e.project
         WHERE d.user_id=$1 AND e.ts >= $2 AND e.ts <= $3
           AND e.kind IN ('present','focus','idle','pause','resume','start','heartbeat')
         ORDER BY e.device_id,e.ts,e.seq LIMIT $4",
            &[&user_id, &(start - CONTEXT), &end, &(MAX_ROWS + 1)],
        )
        .await?;
    if rows.len() > MAX_ROWS as usize {
        return Err(err(StatusCode::UNPROCESSABLE_ENTITY, "too much activity for one response; choose a shorter date range"));
    }
    let mut events: BTreeMap<i64, Vec<Event>> = BTreeMap::new();
    let checkpoints = db
        .query(
            "SELECT f.device_id,f.checkpoint_ts,COALESCE(a.canonical,f.project),f.class FROM retention_focus f
        JOIN devices d ON d.id=f.device_id LEFT JOIN project_aliases a ON a.user_id=d.user_id AND a.alias=f.project
        WHERE d.user_id=$1 AND f.checkpoint_ts<=$2",
            &[&user_id, &(start - CONTEXT)],
        )
        .await?;
    for row in checkpoints {
        let class = serde_json::from_value(serde_json::json!(row.get::<_, String>(3))).unwrap_or(Class::Unknown);
        events.entry(row.get(0)).or_default().push(Event::new(row.get(1), row.get(2), Kind::Focus { class }));
    }
    // A window can remain focused for longer than the requested history. Carry its last known
    // focus forward without inventing any time: only subsequent Present records create coverage.
    let seeds = db
        .query(
            "SELECT d.id,e.body,COALESCE(a.canonical,e.project) FROM devices d
        CROSS JOIN LATERAL (SELECT body,project FROM events WHERE device_id=d.id AND kind='focus' AND ts < $2 ORDER BY ts DESC,seq DESC LIMIT 1) e
        LEFT JOIN project_aliases a ON a.user_id=d.user_id AND a.alias=e.project WHERE d.user_id=$1",
            &[&user_id, &(start - CONTEXT)],
        )
        .await?;
    for row in seeds.into_iter().chain(rows) {
        let body: Value = row.get(1);
        if let Ok(mut event) = serde_json::from_value::<Event>(body) {
            event.project = row.get(2);
            events.entry(row.get(0)).or_default().push(event);
        }
    }
    let mut observed = vec![];
    for (id, ev) in &events {
        observed.extend(accounting::observations(ev, *id));
    }
    let report = accounting::calculate(human, agent, observed, (start, end), project, device);
    let os = db.query("SELECT id,os FROM devices WHERE user_id=$1", &[&user_id]).await?.iter().map(|r| (r.get(0), r.get(1))).collect();
    Ok(Data { report, events, os })
}

async fn activities(db: &impl GenericClient, table: &str, user_id: i64, start: f64, end: f64) -> Res<Vec<Activity>> {
    let class = if table == "spans" { "s.class" } else { "'agent'" };
    let rows = db
        .query(
            &format!(
                "SELECT s.start_ts,s.end_ts,COALESCE(a.canonical,s.project),s.device_id,{class}
         FROM {table} s LEFT JOIN project_aliases a ON a.user_id=s.user_id AND a.alias=s.project
         WHERE s.user_id=$1 AND s.start_ts >= $2 AND s.start_ts < $3 AND s.end_ts > $4
         ORDER BY s.start_ts LIMIT $5"
            ),
            &[&user_id, &(start - MAX_SPAN), &end, &start, &(MAX_ROWS + 1)],
        )
        .await?;
    if rows.len() > MAX_ROWS as usize {
        return Err(err(StatusCode::UNPROCESSABLE_ENTITY, "too much activity for one response; choose a shorter date range"));
    }
    Ok(rows
        .iter()
        .map(|r| Activity { start: r.get::<_, f64>(0).max(start), end: r.get::<_, f64>(1).min(end), project: r.get(2), device_id: r.get(3), class: r.get(4) })
        .collect())
}

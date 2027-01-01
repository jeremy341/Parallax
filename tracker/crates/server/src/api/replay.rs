//! One day's counted time in order, for the day's page: when, which project, which kind of work, on which computer, and
//! what the editor plugins and agents reported. Only the owner reads it. It is built from what is already stored;
//! nothing is recorded for it.

use std::collections::{BTreeMap, BTreeSet};

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};

use super::app::{reply, signed};
use crate::api::stats::{load_carved, reported_languages};
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::{day_start, local_day};
use crate::util::{err, now, Res};
use crate::web::pages::tool_name;
use crate::St;

#[derive(Deserialize)]
pub struct ReplayQ {
    date: Option<String>,
}

async fn body(st: &St, s: Option<Session>, q: ReplayQ) -> Res<Value> {
    let u = signed(s)?.user;
    let tz = u.tz();
    let today = local_day(tz, now());
    let day = match q.date.as_deref().filter(|d| !d.is_empty()) {
        None => today,
        Some(d) => NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| err(StatusCode::BAD_REQUEST, "Choose a date as YYYY-MM-DD."))?,
    };
    if day < NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid epoch") || day > today {
        return Err(err(StatusCode::BAD_REQUEST, "Choose a day from 1970 through today."));
    }
    let start = day_start(tz, day);
    let end = day.succ_opt().map_or(start + 86_400.0, |next| day_start(tz, next));
    let mut spans = load_carved(st, u.id, start, end.min(now() + 60.0)).await?;
    spans.retain(|s| s.class != "agent" && s.end > s.start);
    spans.sort_by(|a, b| a.start.total_cmp(&b.start));

    let c = st.pool.get().await?;
    let devices: Vec<i64> = spans.iter().map(|s| s.device_id).collect::<BTreeSet<_>>().into_iter().collect();
    let names: BTreeMap<i64, String> = c
        .query("SELECT id, name FROM devices WHERE user_id = $1 AND id = ANY($2)", &[&u.id, &devices])
        .await?
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    // Both lists are in time order and the spans don't overlap, so one pass pairs them.
    let mut languages = Vec::new();
    let mut first = 0;
    if !spans.is_empty() {
        for ((from, to), language) in reported_languages(&**c, u.id, start, end).await? {
            while spans.get(first).is_some_and(|s| s.end <= from) {
                first += 1;
            }
            for s in spans[first..].iter().take_while(|s| s.start < to) {
                let (a, b) = (s.start.max(from), s.end.min(to));
                if b > a {
                    languages.push(json!({ "start_s": a - start, "end_s": b - start, "language": language }));
                }
            }
        }
    }
    let tools: Vec<Value> = c
        .query(
            "SELECT project, harness, sum(prompts)::int8 FROM user_tool_days WHERE user_id = $1 AND day = $2
             GROUP BY project, harness ORDER BY 3 DESC, harness",
            &[&u.id, &day],
        )
        .await?
        .iter()
        .map(|r| json!({ "project": r.get::<_, String>(0), "name": tool_name(r.get(1)), "prompts": r.get::<_, i64>(2) }))
        .collect();
    // An older upload may have left a day's total and no times.
    let stored_s: f64 = c
        .query_one(
            "SELECT COALESCE(sum(seconds), 0)::float8 FROM user_days WHERE user_id = $1 AND day = $2 AND class <> 'agent'",
            &[&u.id, &day],
        )
        .await?
        .get(0);
    let computer = |id: i64| devices.binary_search(&id).unwrap_or_default();
    let computers: Vec<&str> = devices.iter().map(|id| names.get(id).map_or("", String::as_str)).collect();
    let spans: Vec<Value> = spans
        .iter()
        .map(|s| {
            json!({ "start_s": s.start - start, "end_s": s.end - start, "project": s.project.as_deref().unwrap_or_default(),
                "kind": s.class, "computer": computer(s.device_id) })
        })
        .collect();
    Ok(json!({ "date": day.to_string(), "today": today.to_string(), "timezone": tz.name(), "day_start_ts": start,
        "day_end_ts": end, "stored_s": stored_s, "computers": computers, "spans": spans, "languages": languages,
        "tools": tools }))
}

pub async fn replay(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<ReplayQ>) -> Response {
    reply(body(&st, s, q).await)
}

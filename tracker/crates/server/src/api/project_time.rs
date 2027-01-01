//! Hackatime's `authenticated/project_time`: a person's counted time on named projects, which programs read hours with.

use std::collections::{HashMap, HashSet};

use axum::extract::{Query, State};
use axum::http::{Extensions, HeaderMap, StatusCode};
use axum::Json;
use chrono::{DateTime, NaiveDate};
use parallax_core::{total_secs, union};
use serde_json::{json, Value};

use crate::aliases;
use crate::api::read::{app_caller, category, P};
use crate::api::stats::{hidden_projects, load_carved, Span};
use crate::util::{err, AppError, Res};
use crate::St;

const MAX_PROJECTS: usize = 50;
const MAX_RANGE_DAYS: i64 = 366;

fn bad(message: &str) -> AppError {
    err(StatusCode::BAD_REQUEST, message)
}

/// `projects=a,b`, or `projects[]=a&projects[]=b`.
fn names(q: &[(String, String)]) -> Res<Vec<String>> {
    let mut raw: Vec<&str> = q.iter().filter(|(k, _)| k == "projects[]").map(|(_, v)| v.as_str()).collect();
    if raw.is_empty() {
        raw = q.iter().rev().find(|(k, _)| k == "projects").map_or_else(Vec::new, |(_, v)| v.split(',').collect());
    }
    let mut seen = HashSet::new();
    let names: Vec<String> = raw.into_iter().map(str::trim).filter(|n| !n.is_empty() && seen.insert(*n)).map(String::from).collect();
    match names.len() {
        0 => Err(bad("projects is required")),
        n if n > MAX_PROJECTS => Err(bad(&format!("at most {MAX_PROJECTS} projects per request"))),
        _ => Ok(names),
    }
}

/// A UTC day (`YYYY-MM-DD`, the end day included) or epoch seconds (the end excluded).
fn bound(p: &P, key: &str, end: bool) -> Res<i64> {
    let value = p.get(key).ok_or_else(|| bad(&format!("{key} is required")))?;
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let parts: Vec<&str> = value.split('-').collect();
    let day = matches!(parts.as_slice(), [y, m, d] if y.len() == 4 && m.len() == 2 && d.len() == 2 && digits(y) && digits(m) && digits(d));
    let ts = if day {
        NaiveDate::parse_from_str(value, "%Y-%m-%d")
            .ok()
            .and_then(|d| if end { d.succ_opt() } else { Some(d) })
            .and_then(|d| d.and_hms_opt(0, 0, 0))
            .map(|d| d.and_utc().timestamp())
    } else if (9..=11).contains(&value.len()) && digits(value) {
        value.parse().ok()
    } else {
        None
    };
    ts.ok_or_else(|| bad(&format!("invalid {key}: use YYYY-MM-DD or epoch seconds")))
}

fn stamp(t: i64) -> String {
    DateTime::from_timestamp(t, 0).map_or_else(String::new, |d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string())
}

pub(crate) async fn show(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Query(q): Query<Vec<(String, String)>>,
) -> Res<Json<Value>> {
    let p = P(q.iter().cloned().collect::<HashMap<_, _>>());
    // A banned person's token is refused here, so `banned` is always false, as on Hackatime's OAuth route.
    let a = app_caller(&st, &h, &ext, &p, "read", false).await?;
    let names = names(&q)?;
    let start = bound(&p, "start_date", false)?;
    let end = bound(&p, "end_date", true)?;
    if end <= start {
        return Err(bad("end_date must be after start_date"));
    }
    if end - start > MAX_RANGE_DAYS * 86_400 {
        return Err(bad(&format!("the range may span at most {MAX_RANGE_DAYS} days")));
    }

    let hidden = hidden_projects(&st, a.user_id).await?;
    let merged = aliases::map(&st.pool.get().await?, a.user_id).await?;
    let spans = load_carved(&st, a.user_id, start as f64, end as f64).await?;
    let seconds = |spans: &[&Span]| total_secs(&union(spans.iter().map(|s| (s.start, s.end)).collect())).round_ties_even() as i64;
    // Each second belongs to one project, and two names for one project count it once.
    let mut counted = HashSet::new();
    let (mut total, mut ai_total) = (0, 0);
    let rows: Vec<Value> = names
        .iter()
        .map(|name| {
            let project = aliases::canonical(&merged, name);
            // A hidden project answers exactly like one that does not exist.
            let shown = !hidden.contains(name) && !hidden.contains(project) && counted.insert(project.to_string());
            let own: Vec<&Span> = spans.iter().filter(|s| shown && s.project.as_deref() == Some(project)).collect();
            let ai: Vec<&Span> = own.iter().copied().filter(|s| category(&s.class) == "ai coding").collect();
            let (secs, ai) = (seconds(&own), seconds(&ai));
            total += secs;
            ai_total += ai;
            json!({ "name": name, "total_seconds": secs, "ai_seconds": ai, "lapse_seconds": 0, "lapse_clips": [] })
        })
        .collect();
    Ok(Json(json!({
        "user_id": a.user_id,
        "banned": false,
        "start_time": stamp(start),
        "end_time": stamp(end),
        "total_seconds": total,
        "ai_seconds": ai_total,
        "lapse_seconds": 0,
        "projects": rows,
    })))
}

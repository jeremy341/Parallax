//! The longest unbroken stretches of counted time in a range. A gap under two minutes does not break one, and is not
//! counted in its length. Only the owner reads it.

use std::collections::BTreeMap;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};

use super::app::{date_range, reply, signed};
use crate::api::stats::{load_carved, Span};
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::{day_start, local_day};
use crate::util::{err, now, Res};
use crate::St;

const GAP: f64 = 120.0;
const LONG: f64 = 25.0 * 60.0;
const SHOWN: usize = 10;

struct Stretch<'a> {
    start: f64,
    end: f64,
    seconds: f64,
    projects: BTreeMap<&'a str, f64>,
}

/// `spans` don't overlap, as carved ones don't.
fn join(spans: &[Span]) -> Vec<Stretch<'_>> {
    let mut sorted: Vec<&Span> = spans.iter().filter(|s| s.class != "agent" && s.end > s.start).collect();
    sorted.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut out: Vec<Stretch> = Vec::new();
    for span in sorted {
        if out.last().is_none_or(|last| span.start - last.end >= GAP) {
            out.push(Stretch { start: span.start, end: span.end, seconds: 0.0, projects: BTreeMap::new() });
        }
        let last = out.last_mut().expect("just pushed");
        last.end = last.end.max(span.end);
        last.seconds += span.end - span.start;
        *last.projects.entry(span.project.as_deref().unwrap_or_default()).or_default() += span.end - span.start;
    }
    out
}

/// Where most of it went; the first by name of equals.
fn main_project<'a>(s: &Stretch<'a>) -> &'a str {
    s.projects.iter().fold(("", 0.0), |best, (p, secs)| if *secs > best.1 { (p, *secs) } else { best }).0
}

#[derive(Deserialize)]
pub struct FocusQ {
    from: Option<String>,
    to: Option<String>,
}

async fn body(st: &St, s: Option<Session>, q: FocusQ) -> Res<Value> {
    let u = signed(s)?.user;
    let tz = u.tz();
    let at = now();
    let today = local_day(tz, at);
    let (from, to) = date_range(&q.from, &q.to, today)?;
    if from < NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid epoch") || from > today {
        return Err(err(StatusCode::BAD_REQUEST, "Choose days from 1970 through today."));
    }
    let to = to.min(today);
    let hi = (at + 60.0).min(to.succ_opt().map_or(at + 60.0, |next| day_start(tz, next)));
    let spans = load_carved(st, u.id, day_start(tz, from), hi).await?;
    let mut stretches = join(&spans);
    let long: Vec<f64> = stretches.iter().map(|s| s.seconds).filter(|s| *s > LONG).collect();
    let average = (!long.is_empty()).then(|| long.iter().sum::<f64>() / long.len() as f64);
    // Longest first, the earlier of equals.
    stretches.sort_by(|a, b| b.seconds.total_cmp(&a.seconds).then(a.start.total_cmp(&b.start)));
    let longest: Vec<Value> = stretches
        .iter()
        .take(SHOWN)
        .map(|s| json!({ "date": local_day(tz, s.start).to_string(), "seconds": s.seconds, "project": main_project(s) }))
        .collect();
    Ok(json!({
        "from": from.to_string(), "to": to.to_string(), "today": today.to_string(), "timezone": tz.name(),
        "longest": longest, "over_25_min": long.len(), "average_over_25_min_s": average,
    }))
}

/// `GET /api/app/focus`.
pub async fn get(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<FocusQ>) -> Response {
    reply(body(&st, s, q).await)
}

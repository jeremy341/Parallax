//! One day's counted time in order, for the replay page: when, which project, which kind of work. Only the owner reads
//! it. It is built from the stored spans; nothing is recorded for it.

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};

use super::app::{reply, signed};
use crate::api::stats::load_carved;
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::{day_start, local_day};
use crate::util::{err, now, Res};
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
    let spans: Vec<Value> = spans
        .into_iter()
        .map(|s| json!({ "start_s": s.start - start, "end_s": s.end - start, "project": s.project.unwrap_or_default(), "kind": s.class }))
        .collect();
    Ok(json!({ "date": day.to_string(), "today": today.to_string(), "timezone": tz.name(), "day_s": end - start, "spans": spans }))
}

pub async fn replay(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<ReplayQ>) -> Response {
    reply(body(&st, s, q).await)
}

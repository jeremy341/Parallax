//! Hackatime's `/api/summary`: one account's projects and languages over a range, for anybody when the profile is
//! public. Hidden projects keep their time and share one name, as on the other public reads.

use std::collections::{HashMap, HashSet};

use axum::extract::{Query, State};
use axum::http::{Extensions, HeaderMap, StatusCode};
use axum::middleware::from_fn;
use axum::routing::get;
use axum::{Json, Router};
use chrono::{Datelike, Days, Months, NaiveDate, Utc};
use parallax_core::union;
use serde_json::{json, Value};

use crate::api::badges::public_user;
use crate::api::read::{bounded, cors, iso, parse_time};
use crate::api::sharing;
use crate::api::stats::{by, languages, load_carved};
use crate::limits::{self, Bucket};
use crate::util::{err, Res};
use crate::St;

const DAY: f64 = 86_400.0;

pub fn routes() -> Router<St> {
    Router::new().route("/api/summary", get(summary)).layer(from_fn(cors))
}

/// The first and last UTC day asked for. Both explicit dates win over a keyword.
fn days(q: &HashMap<String, String>, today: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
    let either = |a: &str, b: &str| q.get(a).or_else(|| q.get(b)).filter(|v| !v.trim().is_empty());
    if let (Some(from), Some(to)) = (either("from", "start"), either("to", "end")) {
        let day = |s: &str| chrono::DateTime::from_timestamp(parse_time(s)?.floor() as i64, 0).map(|t| t.date_naive());
        return Some((day(from)?, day(to)?));
    }
    let back = |n: u64| today.checked_sub_days(Days::new(n));
    let months = |d: NaiveDate, n: u32| d.checked_sub_months(Months::new(n));
    let month = today.with_day(1)?;
    let month_end = month.checked_add_months(Months::new(1))?.pred_opt()?;
    let monday = back(today.weekday().num_days_from_monday().into())?;
    let epoch = NaiveDate::default();
    Some(match q.get("interval").or_else(|| q.get("range")).map(String::as_str) {
        Some("today") => (today, today),
        Some("yesterday") => (back(1)?, back(1)?),
        Some("week" | "7_days") => (monday, monday.checked_add_days(Days::new(6))?),
        Some("last_7_days") => (back(7)?, today),
        Some("month" | "30_days") => (month, month_end),
        Some("last_30_days") => (back(30)?, today),
        Some("6_months") => (months(month, 5)?, month_end),
        Some("last_6_months") => (months(today, 6)?, today),
        Some("year" | "12_months") => (NaiveDate::from_ymd_opt(today.year(), 1, 1)?, NaiveDate::from_ymd_opt(today.year(), 12, 31)?),
        Some("last_12_months" | "last_year") => (months(today, 12)?, today),
        Some("any" | "all_time") | None => (epoch, today),
        Some(_) => (today, today),
    })
}

/// Largest first, whole seconds.
fn keyed(mut items: Vec<(String, f64)>) -> Vec<Value> {
    items.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    items
        .into_iter()
        .map(|(key, secs)| (key, secs.round() as i64))
        .filter(|(_, secs)| *secs > 0)
        .map(|(key, total)| json!({ "key": if key.is_empty() { "Other" } else { &key }, "total": total }))
        .collect()
}

async fn summary(State(st): State<St>, h: HeaderMap, ext: Extensions, Query(q): Query<HashMap<String, String>>) -> Res<Json<Value>> {
    limits::check_ip(&st, Bucket::Api, &ext, &h)?;
    let ident = q.get("user_id").or_else(|| q.get("user")).filter(|v| !v.trim().is_empty());
    let ident = ident.ok_or_else(|| err(StatusCode::BAD_REQUEST, "Missing required parameter: user_id"))?;
    let user_id = public_user(&st, ident).await?;
    let (first, last) = days(&q, Utc::now().date_naive()).ok_or_else(|| err(StatusCode::BAD_REQUEST, "Invalid date range"))?;
    let midnight = |d: NaiveDate| d.signed_duration_since(NaiveDate::default()).num_days() as f64 * DAY;
    let (start, end) = bounded((midnight(first), midnight(last) + DAY));

    let hidden: HashSet<String> = sharing::unnamed(&st, user_id).await?;
    let shows = sharing::shows(&st.pool.get().await?, user_id).await?;
    let spans = load_carved(&st, user_id, start, end).await?;
    let spans: Vec<_> = spans.iter().filter(|s| s.end > s.start).collect();
    let credit = union(spans.iter().map(|s| (s.start, s.end)).collect());
    let projects = by(&spans, |s| {
        let name = s.project.as_deref().unwrap_or_default();
        if hidden.contains(name) { "Private projects".to_string() } else { name.to_string() }
    });
    Ok(Json(json!({
        "user_id": q.get("user"),
        "from": iso(start),
        "to": iso(end - 1.0),
        "projects": keyed(projects),
        "languages": keyed(if shows.languages { languages(&st, user_id, &credit, start, end).await? } else { Vec::new() }),
        "editors": {},
        "operating_systems": {},
        "machines": {},
        "categories": {},
        "branches": {},
        "entities": {},
        "labels": {},
    })))
}

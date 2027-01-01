//! Hackatime's WakaTime-compatible reads, for the owner of an editor key. They are that person's own, so hidden
//! projects keep their names, as on the other reads with that key.

use std::collections::{BTreeMap, HashMap};

use axum::extract::{Path, Query, State};
use axum::http::{header, Extensions, HeaderMap, StatusCode};
use axum::middleware::from_fn;
use axum::routing::get;
use axum::{Json, Router};
use chrono::{Days, NaiveDate, SecondsFormat, TimeZone, Utc};
use chrono_tz::Tz;
use parallax_core::{total_secs, union, Interval};
use serde_json::{json, Value};

use crate::aliases;
use crate::api::goals;
use crate::api::read::{cors, detailed, digital, simple};
use crate::api::stats::{load_carved, reported_languages, Span};
use crate::auth::{User, USER_COLUMNS};
use crate::credit::{day_start, local_day};
use crate::limits::Bucket;
use crate::totals;
use crate::util::{err, now, Res};
use crate::wakatime::{key_user, KeyQ};
use crate::St;

const MAX_SUMMARY_DAYS: i64 = 366;

pub fn routes() -> Router<St> {
    Router::new()
        // Some clients link this as the dashboard.
        .route("/api/hackatime/v1", get(|| async { (StatusCode::FOUND, [(header::LOCATION, "/")]) }))
        .route("/api/hackatime/v1/users/{id}", get(show_user))
        .route("/api/hackatime/v1/users/{id}/summaries", get(summaries))
        .route("/api/hackatime/v1/users/{id}/statusbar/today", get(status_bar_today))
        .route("/api/hackatime/v1/users/current/stats/last_7_days", get(stats_last_7_days))
        .layer(from_fn(cors))
}

struct Own {
    user: User,
    slack_id: Option<String>,
    avatar_url: Option<String>,
    created_at: f64,
}

async fn own(st: &St, h: &HeaderMap, ext: &Extensions, q: &KeyQ, named: Option<&str>) -> Res<Own> {
    let id = key_user(st, h, ext, q, named, Bucket::ApiKey).await?;
    let r = st
        .pool
        .get()
        .await?
        .query_one(
            &format!("SELECT {USER_COLUMNS}, u.slack_id, u.avatar_url, extract(epoch FROM u.created_at)::float8 AS made FROM users u WHERE u.id = $1"),
            &[&id],
        )
        .await?;
    Ok(Own { user: User::from_row(&r), slack_id: r.get("slack_id"), avatar_url: r.get("avatar_url"), created_at: r.get("made") })
}

/// As Rails writes a time: `Z` for UTC, else the offset.
fn stamp(tz: Tz, t: f64) -> String {
    tz.from_utc_datetime(&Utc.timestamp_opt(t.floor() as i64, 0).single().unwrap_or_default().naive_utc())
        .to_rfc3339_opts(SecondsFormat::Secs, true)
}

async fn show_user(State(st): State<St>, h: HeaderMap, ext: Extensions, Path(id): Path<String>, Query(q): Query<KeyQ>) -> Res<Json<Value>> {
    let o = own(&st, &h, &ext, &q, Some(&id)).await?;
    let u = &o.user;
    let name = u.display_name.as_deref().unwrap_or(&u.username);
    let made = stamp(chrono_tz::UTC, o.created_at);
    Ok(Json(json!({ "data": {
        "id": u.id.to_string(),
        "username": u.username,
        "display_name": name,
        "full_name": name,
        "photo": o.avatar_url,
        "timezone": u.timezone,
        "created_at": made,
        // No later change to an account is dated.
        "modified_at": made,
        "plan": "free",
    } })))
}

/// Counted seconds by local day and then by `key`, for carved spans, which never overlap.
fn by_day(spans: &[Span], tz: Tz, key: impl Fn(&Span) -> String) -> BTreeMap<NaiveDate, BTreeMap<String, f64>> {
    let mut days: BTreeMap<NaiveDate, BTreeMap<String, f64>> = BTreeMap::new();
    for s in spans {
        let mut from = s.start;
        while from < s.end {
            let day = local_day(tz, from);
            let next = day.succ_opt().map_or(s.end, |d| day_start(tz, d));
            let to = if next > from { s.end.min(next) } else { s.end };
            *days.entry(day).or_default().entry(key(s)).or_default() += to - from;
            from = to;
        }
    }
    days
}

fn duration(total: i64) -> Value {
    json!({
        "total_seconds": total,
        "hours": total / 3600,
        "minutes": (total % 3600) / 60,
        "seconds": total % 60,
        "digital": digital(total),
        "decimal": format!("{:.2}", total as f64 / 3600.0),
        "text": spoken(total),
    })
}

fn spoken(total: i64) -> String {
    Some(detailed(total)).filter(|t| !t.is_empty()).unwrap_or_else(|| "0s".into())
}

fn percent(part: i64, total: i64) -> f64 {
    if total > 0 { (10_000.0 * part as f64 / total as f64).round() / 100.0 } else { 0.0 }
}

fn day_summary(date: NaiveDate, projects: Option<&BTreeMap<String, f64>>, tz: Tz, today: NaiveDate) -> (i64, Value) {
    let total = projects.map_or(0.0, |p| p.values().sum::<f64>()).round() as i64;
    let mut rows: Vec<(&str, i64)> = projects.into_iter().flatten().map(|(n, s)| (n.as_str(), s.round() as i64)).filter(|r| r.1 > 0).collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let projects: Vec<Value> = rows
        .into_iter()
        .map(|(name, secs)| {
            let mut row = duration(secs);
            row["name"] = json!(name);
            row["percent"] = json!(percent(secs, total));
            row
        })
        .collect();
    let text = match (today - date).num_days() {
        0 => "Today".to_string(),
        1 => "Yesterday".to_string(),
        _ => date.format("%B %d, %Y").to_string(),
    };
    let start = day_start(tz, date);
    let end = date.succ_opt().map_or(start + 86_400.0, |d| day_start(tz, d)) - 1.0;
    let value = json!({
        "grand_total": duration(total),
        "branches": [],
        "categories": [],
        "dependencies": [],
        "editors": [],
        "entities": [],
        "languages": [],
        "machines": [],
        "operating_systems": [],
        "projects": projects,
        "range": { "date": date.to_string(), "start": stamp(chrono_tz::UTC, start), "end": stamp(chrono_tz::UTC, end), "text": text, "timezone": tz.name() },
    });
    (total, value)
}

/// `YYYY-MM-DD` and nothing else.
fn strict_date(s: &str) -> Option<NaiveDate> {
    let shaped = s.len() == 10 && s.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
    shaped.then(|| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()).flatten()
}

fn project_of(s: &Span) -> String {
    s.project.clone().filter(|p| !p.is_empty()).unwrap_or_else(|| "Other".into())
}

async fn summaries(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Path(id): Path<String>,
    Query(key): Query<KeyQ>,
    Query(q): Query<HashMap<String, String>>,
) -> Res<Json<Value>> {
    let u = own(&st, &h, &ext, &key, Some(&id)).await?.user;
    let bad = |m: &str| err(StatusCode::BAD_REQUEST, m);
    let date = |k: &str| q.get(k).and_then(|v| strict_date(v));
    let (Some(first), Some(last)) = (date("start"), date("end")) else {
        return Err(bad("start and end must be valid dates in YYYY-MM-DD format"));
    };
    if last < first {
        return Err(bad("end must not be before start"));
    }
    if (last - first).num_days() >= MAX_SUMMARY_DAYS {
        return Err(bad("date range cannot exceed 366 days"));
    }
    let tz: Tz = match q.get("timezone").filter(|z| !z.trim().is_empty()) {
        Some(z) => z.parse().map_err(|_| bad("Invalid timezone"))?,
        None => u.tz(),
    };
    let after = last.succ_opt().ok_or_else(|| bad("Invalid date range"))?;
    let mut spans = load_carved(&st, u.id, day_start(tz, first), day_start(tz, after)).await?;
    if let Some(project) = q.get("project").filter(|p| !p.trim().is_empty()) {
        let merged = aliases::map(&st.pool.get().await?, u.id).await?;
        let project = aliases::canonical(&merged, project);
        spans.retain(|s| s.project.as_deref() == Some(project));
    }
    let days = by_day(&spans, tz, project_of);
    let today = local_day(tz, now());
    let data: Vec<(i64, Value)> = first.iter_days().take_while(|d| *d <= last).map(|d| day_summary(d, days.get(&d), tz, today)).collect();
    let total: i64 = data.iter().map(|d| d.0).sum();
    let count = data.len() as i64;
    let active = data.iter().filter(|d| d.0 > 0).count() as i64;
    let average = total / count.max(1);
    let mut cumulative = duration(total);
    // Hackatime puts the whole total under `seconds` here and has no `total_seconds`.
    cumulative["seconds"] = json!(total);
    cumulative.as_object_mut().map(|o| o.remove("total_seconds"));
    Ok(Json(json!({
        "data": data.into_iter().map(|d| d.1).collect::<Vec<_>>(),
        "cumulative_total": cumulative,
        "daily_average": {
            "holidays": count - active,
            "days_including_holidays": count,
            "days_minus_holidays": active,
            "seconds": average,
            "seconds_including_other_language": average,
            "text": spoken(average),
            "text_including_other_language": spoken(average),
        },
        "start": first.to_string(),
        "end": last.to_string(),
    })))
}

/// Today's counted time and the daily goal, by the dashboard's figures.
async fn status_bar_today(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Path(id): Path<String>,
    Query(q): Query<KeyQ>,
) -> Res<Json<Value>> {
    let u = own(&st, &h, &ext, &q, Some(&id)).await?.user;
    let (all, counted) = goals::progress(&st, u.id, u.tz(), now()).await?;
    let total = totals::of(&counted.day, None).round() as i64;
    let mut text = if total == 0 { "Start coding!".to_string() } else { simple(total) };
    let goal = all.iter().find(|g| g.period == "day" && g.languages.is_empty());
    if let Some(g) = goal {
        text = format!("{text} / {} goal", simple(g.target_s));
    }
    let mut data = json!({ "grand_total": { "text": text, "total_seconds": total } });
    if let Some(g) = goal {
        let tracked = g.done_s.round() as i64;
        data["goal"] = json!({
            "target_seconds": g.target_s,
            "tracked_seconds": tracked,
            "completion_percent": ((100.0 * tracked as f64 / g.target_s as f64).round() as i64).min(100),
            "complete": tracked >= g.target_s,
        });
    }
    Ok(Json(json!({ "data": data })))
}

fn hours_minutes(total: i64) -> String {
    format!("{} hrs {} mins", total / 3600, (total % 3600) / 60)
}

fn share(name: &str, secs: i64, percent: f64) -> Value {
    let (hours, minutes, seconds) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    json!({
        "name": name,
        "total_seconds": secs,
        "percent": percent,
        "digital": format!("{hours}:{minutes:02}:{seconds:02}"),
        "text": hours_minutes(secs),
        "hours": hours,
        "minutes": minutes,
        "seconds": seconds,
    })
}

/// Largest first, each as a share of the list.
fn shares(items: impl IntoIterator<Item = (String, f64)>) -> Vec<Value> {
    let mut rows: Vec<(String, i64)> = items.into_iter().map(|(n, s)| (n, s.round() as i64)).filter(|r| r.1 > 0).collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let total: i64 = rows.iter().map(|r| r.1).sum();
    rows.into_iter().map(|(n, s)| share(if n.is_empty() { "unknown" } else { &n }, s, percent(s, total))).collect()
}

/// Counted time by what `key` gives for each span.
fn grouped(spans: &[Span], key: impl Fn(&Span) -> String) -> BTreeMap<String, f64> {
    let mut by: BTreeMap<String, f64> = BTreeMap::new();
    for s in spans {
        *by.entry(key(s)).or_default() += s.end - s.start;
    }
    by
}

/// Counted time under what editor heartbeats said at the time, as languages are worked out.
fn labelled(credit: &[Interval], said: Vec<(Interval, String)>) -> BTreeMap<String, f64> {
    let mut by: BTreeMap<String, f64> = BTreeMap::new();
    for ((from, to), name) in said {
        let first = credit.partition_point(|c| c.1 <= from);
        let secs: f64 = credit[first..].iter().take_while(|c| c.0 < to).map(|c| (c.1.min(to) - c.0.max(from)).max(0.0)).sum();
        if secs > 0.0 {
            *by.entry(name).or_default() += secs;
        }
    }
    by
}

/// `reported_languages` for the editor column.
async fn reported_editors(st: &St, user_id: i64, start: f64, end: f64) -> Res<Vec<(Interval, String)>> {
    let rows = st
        .pool
        .get()
        .await?
        .query(
            "SELECT time, editor FROM heartbeats WHERE user_id = $1 AND time >= $2 AND time < $3 AND editor IS NOT NULL ORDER BY time",
            &[&user_id, &(start - 120.0), &end],
        )
        .await?;
    Ok(rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let t: f64 = r.get(0);
            let next = rows.get(i + 1).map_or(t + 120.0, |n| n.get::<_, f64>(0));
            ((t, next.min(t + 120.0)), r.get(1))
        })
        .collect())
}

async fn stats_last_7_days(State(st): State<St>, h: HeaderMap, ext: Extensions, Query(q): Query<KeyQ>) -> Res<Json<Value>> {
    let o = own(&st, &h, &ext, &q, None).await?;
    let (u, tz) = (&o.user, o.user.tz());
    let today = local_day(tz, now());
    let first = today.checked_sub_days(Days::new(7)).unwrap_or(today);
    let start = day_start(tz, first);
    let end = today.succ_opt().map_or(now(), |d| day_start(tz, d));
    let spans = load_carved(&st, u.id, start, end).await?;
    let credit = union(spans.iter().map(|s| (s.start, s.end)).collect());
    let total = total_secs(&credit).round() as i64;
    let days = by_day(&spans, tz, project_of).len() as i64;
    let average = if days > 0 { (10.0 * total as f64 / days as f64).round() / 10.0 } else { 0.0 };
    let devices: HashMap<i64, String> = st
        .pool
        .get()
        .await?
        .query("SELECT id, name FROM devices WHERE user_id = $1", &[&u.id])
        .await?
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    let languages = reported_languages(&**st.pool.get().await?, u.id, start, end).await?;
    let editors = reported_editors(&st, u.id, start, end).await?;
    Ok(Json(json!({ "data": {
        "username": o.slack_id,
        "user_id": o.slack_id,
        "start": stamp(tz, start),
        "end": stamp(tz, end - 1.0),
        "status": "ok",
        "total_seconds": total,
        "daily_average": average,
        "days_including_holidays": days,
        "range": "last_7_days",
        "human_readable_range": "Last 7 Days",
        "human_readable_total": hours_minutes(total),
        "human_readable_daily_average": hours_minutes(average as i64),
        "is_coding_activity_visible": true,
        "is_other_usage_visible": true,
        "editors": shares(labelled(&credit, editors)),
        "languages": shares(labelled(&credit, languages)),
        "machines": shares(grouped(&spans, |s| devices.get(&s.device_id).cloned().unwrap_or_default())),
        "projects": shares(grouped(&spans, project_of)),
        "operating_systems": [],
        "categories": [share("coding", total, 100.0)],
    } })))
}

//! One month or year looked back on, beside the one before. Only the owner reads it. It is worked out from the daily
//! totals and stored times when asked, as the weekly recap is; nothing is stored for it.

use std::collections::BTreeMap;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use chrono::{DateTime, Datelike, Days, Months, NaiveDate, Timelike};
use chrono_tz::Tz;
use parallax_core::{union, Interval};
use serde::Deserialize;
use serde_json::{json, Value};

use super::app::{reply, signed};
use super::week::{sum_of, Sum, WORKED_SECONDS};
use crate::aliases::{self, canon_commits};
use crate::api::stats::{overlap, HEARTBEAT_SPAN};
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::{day_start, local_day, MAX_SPAN};
use crate::streak::DAY_SECONDS;
use crate::totals::{self, ByDay};
use crate::util::{err, now, Res};
use crate::web::pages::tool_name;
use crate::St;

const TOP: usize = 5;

#[derive(Deserialize)]
pub struct RecapQ {
    /// `YYYY-MM`.
    month: Option<String>,
    year: Option<i32>,
}

/// A month or year: its first and last day, and the first day of the one before.
struct Period {
    kind: &'static str,
    from: NaiveDate,
    to: NaiveDate,
    before: NaiveDate,
}

fn period(q: &RecapQ, today: NaiveDate) -> Res<Period> {
    let bad = || err(StatusCode::BAD_REQUEST, "Choose a month as YYYY-MM or a year, from 1970 through now.");
    let (kind, from, length) = match (q.month.as_deref().filter(|m| !m.is_empty()), q.year) {
        (Some(_), Some(_)) => return Err(bad()),
        (Some(m), None) => ("month", NaiveDate::parse_from_str(&format!("{m}-01"), "%Y-%m-%d").map_err(|_| bad())?, 1),
        (None, Some(y)) => ("year", NaiveDate::from_ymd_opt(y, 1, 1).ok_or_else(bad)?, 12),
        (None, None) => ("month", today.with_day(1).unwrap_or(today), 1),
    };
    if from.year() < 1970 || from > today {
        return Err(bad());
    }
    let months = Months::new(length);
    let to = from.checked_add_months(months).and_then(|next| next.pred_opt()).ok_or_else(bad)?;
    let before = from.checked_sub_months(months).ok_or_else(bad)?;
    Ok(Period { kind, from, to, before })
}

/// The days' counted time, largest first, ties by name.
fn largest(map: BTreeMap<&str, f64>) -> Vec<(&str, f64)> {
    let mut list: Vec<(&str, f64)> = map.into_iter().filter(|r| r.1 > 0.0).collect();
    list.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    list
}

fn longest_streak(days: &ByDay, from: NaiveDate, to: NaiveDate) -> u32 {
    let (mut best, mut run, mut last) = (0, 0, None::<NaiveDate>);
    for (date, by) in days.range(from..=to) {
        if by.values().sum::<f64>() < DAY_SECONDS {
            continue;
        }
        run = if last.and_then(|l| l.succ_opt()) == Some(*date) { run + 1 } else { 1 };
        last = Some(*date);
        best = best.max(run);
    }
    best
}

/// Counted seconds in each local hour of the day. The stretches don't overlap.
fn by_hour(tz: Tz, stretches: &[Interval]) -> [f64; 24] {
    let mut hours = [0.0; 24];
    for &(mut at, end) in stretches {
        while at < end {
            let Some(local) = DateTime::from_timestamp(at as i64, 0).map(|t| t.with_timezone(&tz)) else { break };
            let into = f64::from(local.minute() * 60 + local.second()) + at.fract();
            let next = (at - into + 3600.0).min(end);
            hours[local.hour() as usize] += next - at;
            at = next;
        }
    }
    hours
}

/// Counted time between `lo` and `hi` on any computer, as stretches in order that don't overlap.
pub(crate) async fn stretches(st: &St, user_id: i64, lo: f64, hi: f64) -> Res<Vec<Interval>> {
    let rows = st
        .pool
        .get()
        .await?
        .query(
            "SELECT start_ts, end_ts FROM spans
             WHERE user_id = $1 AND start_ts >= $4 AND start_ts < $3 AND end_ts > $2 AND class <> 'agent'",
            &[&user_id, &lo, &hi, &(lo - MAX_SPAN)],
        )
        .await?;
    Ok(union(rows.iter().map(|r| (r.get::<_, f64>(0).max(lo), r.get::<_, f64>(1).min(hi))).filter(|(a, b)| b > a).collect()))
}

/// What editor plugins reported, as `reported_languages` has it: each report holds until the next, two minutes at most.
/// Reports of one language that follow on from each other are joined in the database, a year holding a great many.
pub(crate) async fn language_runs(st: &St, user_id: i64, lo: f64, hi: f64) -> Res<Vec<(Interval, String)>> {
    let rows = st
        .pool
        .get()
        .await?
        .query(
            "SELECT min(time), max(till), language FROM (
                 SELECT time, language, till, count(*) FILTER (WHERE starts) OVER (ORDER BY time ROWS UNBOUNDED PRECEDING) AS run FROM (
                     SELECT time, language, till,
                            (language IS DISTINCT FROM lag(language) OVER w OR time > lag(till) OVER w) IS NOT FALSE AS starts
                     FROM (
                         SELECT time, language, LEAST(lead(time) OVER (ORDER BY time), time + $4::float8) AS till
                         FROM heartbeats WHERE user_id = $1 AND time >= $2 AND time < $3 AND language IS NOT NULL
                     ) reports
                     WINDOW w AS (ORDER BY time)
                 ) marked
             ) numbered
             GROUP BY run, language",
            &[&user_id, &(lo - HEARTBEAT_SPAN), &hi, &HEARTBEAT_SPAN],
        )
        .await?;
    Ok(rows.iter().map(|r| ((r.get(0), r.get(1)), r.get(2))).collect())
}

fn summary(sum: &Sum) -> Value {
    json!({ "counted_s": sum.counted_s, "active_days": sum.days_worked })
}

/// `now` is a parameter so tests can pick the time.
pub async fn recap(st: &St, user_id: i64, tz: Tz, q: &RecapQ, at: f64) -> Res<Value> {
    let today = local_day(tz, at);
    let p = period(q, today)?;
    let running = today <= p.to;
    let last = p.to.min(today);
    let length = (last - p.from).num_days() as u32 + 1;

    let days = totals::days_by(st, user_id, tz, p.before, last, at).await?;
    let total = sum_of(&days, p.from, length);
    // A running period is set beside as many days of the one before; a finished one beside all of it.
    let before_end = p.from.pred_opt().unwrap_or(p.before);
    let compared = if running { length.min((before_end - p.before).num_days() as u32 + 1) } else { (before_end - p.before).num_days() as u32 + 1 };
    let previous_to = p.before.checked_add_days(Days::new(u64::from(compared) - 1)).unwrap_or(before_end);

    let c = st.pool.get().await?;
    let first_day: Option<NaiveDate> =
        c.query_one("SELECT min(day) FROM user_days WHERE user_id = $1 AND class <> 'agent' AND seconds > 0", &[&user_id]).await?.get(0);
    drop(c);
    let previous = first_day.filter(|first| *first <= previous_to).map(|_| sum_of(&days, p.before, compared));

    let mut projects: BTreeMap<&str, f64> = BTreeMap::new();
    let mut kinds: BTreeMap<&str, f64> = BTreeMap::new();
    let mut weekdays = [0.0; 7];
    let mut months = [0.0; 12];
    for (date, by) in days.range(p.from..=last) {
        for ((project, class), secs) in by {
            if !project.is_empty() {
                *projects.entry(project).or_default() += secs;
            }
            *kinds.entry(class).or_default() += secs;
            weekdays[date.weekday().num_days_from_monday() as usize] += secs;
            months[date.month0() as usize] += secs;
        }
    }
    let shown: Vec<Value> = (0..length)
        .filter_map(|i| p.from.checked_add_days(Days::new(i.into())))
        .map(|date| json!({ "date": date.to_string(), "counted_s": days.get(&date).map_or(0.0, |by| by.values().sum::<f64>()) }))
        .collect();

    let lo = day_start(tz, p.from);
    let hi = (at + 60.0).min(last.succ_opt().map_or(at + 60.0, |next| day_start(tz, next)));
    let (credited, reports) = tokio::try_join!(stretches(st, user_id, lo, hi), language_runs(st, user_id, lo, hi))?;
    let hours = by_hour(tz, &credited);

    let mut languages: BTreeMap<String, f64> = BTreeMap::new();
    for ((from, to), language) in reports {
        let secs = overlap(&credited, from, to);
        if secs > 0.0 {
            *languages.entry(language).or_default() += secs;
        }
    }
    let c = st.pool.get().await?;
    let tools: Vec<(String, i64)> = c
        .query(
            "SELECT harness, sum(prompts)::int8 FROM user_tool_days WHERE user_id = $1 AND day >= $2 AND day <= $3
             GROUP BY harness ORDER BY 2 DESC, harness",
            &[&user_id, &p.from, &last],
        )
        .await?
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    let commits: i64 = c
        .query_one(&format!("SELECT count(*) FROM {} c WHERE c.ts >= $2 AND c.ts < $3", canon_commits!()), &[&user_id, &lo, &hi])
        .await?
        .get(0);
    // The first date a project appears under any of its ids.
    let map = aliases::map(&c, user_id).await?;
    let mut first_seen: BTreeMap<String, f64> = BTreeMap::new();
    for r in c.query("SELECT id, first_seen FROM projects WHERE user_id = $1", &[&user_id]).await? {
        let (id, seen): (String, f64) = (r.get(0), r.get(1));
        let entry = first_seen.entry(aliases::canonical(&map, &id).to_string()).or_insert(seen);
        *entry = entry.min(seen);
    }
    drop(c);

    let projects = largest(projects);
    let project_count = projects.len();
    let new_projects = projects.iter().filter(|(name, _)| first_seen.get(*name).is_some_and(|seen| *seen >= lo)).count();
    let mut languages: Vec<(String, f64)> = languages.into_iter().collect();
    languages.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    // The earliest of equals.
    let busiest = |list: &[f64]| {
        list.iter().enumerate().filter(|(_, s)| **s >= WORKED_SECONDS).fold(None::<(usize, f64)>, |best, (i, s)| match best {
            Some((_, most)) if most >= *s => best,
            _ => Some((i, *s)),
        })
    };
    let prompts: i64 = tools.iter().map(|t| t.1).sum();

    Ok(json!({
        "kind": p.kind, "from": p.from.to_string(), "to": p.to.to_string(), "today": today.to_string(), "timezone": tz.name(),
        "running": running, "days": shown,
        "counted_s": total.counted_s, "active_days": total.days_worked,
        "best_day": total.best.as_ref().map(|b| json!({ "date": b.date.to_string(), "counted_s": b.counted_s })),
        "longest_streak_days": longest_streak(&days, p.from, last),
        "projects": projects.iter().take(TOP).map(|(project, s)| json!({ "project": project, "counted_s": s })).collect::<Vec<_>>(),
        "project_count": project_count, "new_projects": new_projects,
        "languages": languages.iter().take(TOP).map(|(name, s)| json!({ "name": name, "seconds": s })).collect::<Vec<_>>(),
        "kinds": largest(kinds).iter().map(|(kind, s)| json!({ "kind": kind, "seconds": s })).collect::<Vec<_>>(),
        "ai_tools": tools.iter().map(|(id, n)| json!({ "id": id, "name": tool_name(id), "prompts": n })).collect::<Vec<_>>(),
        "prompts": prompts, "commits": commits,
        "weekday_seconds": weekdays, "hour_seconds": hours, "month_seconds": (p.kind == "year").then_some(months),
        "busiest_weekday": busiest(&weekdays).map(|(i, s)| json!({ "weekday": i + 1, "counted_s": s })),
        "busiest_hour": busiest(&hours).map(|(hour, s)| json!({ "hour": hour, "counted_s": s })),
        "previous": previous.as_ref().map(|before| {
            let mut v = summary(before);
            v["from"] = json!(p.before.to_string());
            v["to"] = json!(previous_to.to_string());
            v["change_s"] = json!(total.counted_s - before.counted_s);
            v
        }),
    }))
}

async fn body(st: &St, s: Option<Session>, q: RecapQ) -> Res<Value> {
    let u = signed(s)?.user;
    recap(st, u.id, u.tz(), &q, now()).await
}

/// `GET /api/app/recap`.
pub async fn get(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<RecapQ>) -> Response {
    reply(body(&st, s, q).await)
}

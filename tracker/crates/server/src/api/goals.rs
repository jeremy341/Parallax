//! Coding goals: a daily, weekly or monthly target, for everything or one project, and in all or some languages.
//! Private: only the signed-in owner reads or changes them, and no public page shows them. Weeks start on Monday, in the
//! account's timezone.
//!
//! Progress is the dashboard's figure for the same filter: counted time, and for languages the time an editor plugin's
//! report overlaps it. Past periods are measured against the goal as it is set now.

use std::collections::{BTreeMap, BTreeSet};

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use chrono::{Datelike, Days, Months, NaiveDate};
use chrono_tz::Tz;
use parallax_core::union;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::app::{reply, signed};
use crate::aliases::{self, canon_projects};
use crate::api::stats::{load_spans, overlap, reported_languages};
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::{day_start, local_day};
use crate::totals::{self, ByDay};
use crate::util::{clean, err, now, Res};
use crate::St;

const MAX_GOALS: i64 = 10;
const MAX_LANGUAGES: usize = 10;
/// How far back the languages offered for a goal are looked for.
const OFFERED_DAYS: f64 = 90.0;
/// Past periods in a goal's history.
const PAST_DAYS: u32 = 30;
const PAST_WEEKS: u32 = 12;
const PAST_MONTHS: u32 = 12;

#[derive(Serialize)]
pub struct Goal {
    pub id: i64,
    pub period: String,
    pub project: Option<String>,
    pub languages: Vec<String>,
    /// Weekdays a daily goal does not count, 1 for Monday to 7 for Sunday.
    pub days_off: Vec<i16>,
    /// Whether today is one of them.
    pub off_today: bool,
    pub target_s: i64,
    pub done_s: f64,
}

/// Counted seconds of one goal's filter, by local day.
pub type Daily = BTreeMap<NaiveDate, f64>;

pub fn month_of(day: NaiveDate) -> NaiveDate {
    day.with_day(1).unwrap_or(day)
}

pub fn is_off(days_off: &[i16], day: NaiveDate) -> bool {
    days_off.contains(&(day.weekday().number_from_monday() as i16))
}

/// For each goal that names languages, its seconds on the days `from` through `to`, as the language totals work them
/// out: the reports' time that counted time of the goal's project covers. Keyed by goal id.
pub async fn language_days(st: &St, user_id: i64, tz: Tz, targets: &[Target], from: NaiveDate, to: NaiveDate, at: f64) -> Res<BTreeMap<i64, Daily>> {
    let mut out = BTreeMap::new();
    let wanted: Vec<&Target> = targets.iter().filter(|t| !t.languages.is_empty()).collect();
    if wanted.is_empty() {
        return Ok(out);
    }
    let lo = day_start(tz, from);
    let hi = (at + 60.0).min(to.succ_opt().map_or(at + 60.0, |next| day_start(tz, next)));
    let spans = load_spans(st, user_id, lo, hi).await?;
    let reports = reported_languages(&**st.pool.get().await?, user_id, lo, hi).await?;
    for t in wanted {
        let credited = union(
            spans.iter().filter(|s| t.project.as_deref().is_none_or(|p| s.project.as_deref() == Some(p))).map(|s| (s.start, s.end)).collect(),
        );
        let mut days = Daily::new();
        for ((start, end), language) in &reports {
            if !t.languages.contains(language) {
                continue;
            }
            let (mut a, end) = (start.max(lo), end.min(hi));
            // A report that crosses midnight is split there.
            while a < end {
                let day = local_day(tz, a);
                let next = day.succ_opt().map_or(end, |next| day_start(tz, next));
                let b = if next > a { end.min(next) } else { end };
                let secs = overlap(&credited, a, b);
                if secs > 0.0 {
                    *days.entry(day).or_default() += secs;
                }
                a = b;
            }
        }
        out.insert(t.id, days);
    }
    Ok(out)
}

/// A goal's seconds from `from` through `to`.
pub fn done(t: &Target, days: &ByDay, languages: &BTreeMap<i64, Daily>, from: NaiveDate, to: NaiveDate) -> f64 {
    if !t.languages.is_empty() {
        return languages.get(&t.id).map_or(0.0, |d| d.range(from..=to).map(|(_, s)| s).sum());
    }
    days.range(from..=to)
        .flat_map(|(_, by)| by.iter())
        .filter(|((project, _), _)| t.project.as_deref().is_none_or(|wanted| project == wanted))
        .map(|(_, s)| s)
        .sum()
}

/// Each of the person's goals with the counted time of its period so far, daily ones first.
pub async fn progress(st: &St, user_id: i64, tz: Tz, at: f64) -> Res<(Vec<Goal>, totals::Counted)> {
    let counted = totals::counted(st, user_id, tz, at).await?;
    let targets = targets(st, user_id).await?;
    let today = counted.today;
    let month = month_of(today);
    let monthly = targets.iter().any(|t| t.period == "month" && t.languages.is_empty());
    let month_days = if monthly { totals::days_by(st, user_id, tz, month, today, at).await? } else { ByDay::new() };
    let first = targets.iter().filter(|t| !t.languages.is_empty()).map(|t| match t.period.as_str() {
        "day" => today,
        "week" => counted.monday,
        _ => month,
    });
    let languages = match first.min() {
        Some(from) => language_days(st, user_id, tz, &targets, from, today, at).await?,
        None => BTreeMap::new(),
    };
    let goals = targets
        .into_iter()
        .map(|t| {
            let done_s = match (t.languages.is_empty(), t.period.as_str()) {
                (true, "day") => totals::of(&counted.day, t.project.as_deref()),
                (true, "week") => totals::of(&counted.week, t.project.as_deref()),
                (_, period) => {
                    let from = match period {
                        "day" => today,
                        "week" => counted.monday,
                        _ => month,
                    };
                    done(&t, &month_days, &languages, from, today)
                }
            };
            Goal {
                id: t.id,
                done_s,
                off_today: is_off(&t.days_off, today),
                period: t.period,
                project: t.project,
                languages: t.languages,
                days_off: t.days_off,
                target_s: t.target_s,
            }
        })
        .collect();
    Ok((goals, counted))
}

/// A goal as it is set now. An earlier target is not kept.
pub struct Target {
    pub id: i64,
    pub period: String,
    pub project: Option<String>,
    pub languages: Vec<String>,
    pub days_off: Vec<i16>,
    pub target_s: i64,
    /// When the goal was made, in Unix seconds. Changing the target leaves it.
    pub made: f64,
}

/// The person's goals, daily ones first, then weekly and monthly.
pub async fn targets(st: &St, user_id: i64) -> Res<Vec<Target>> {
    let c = st.pool.get().await?;
    let map = aliases::map(&c, user_id).await?;
    let rows = c
        .query(
            "SELECT id, period, project, target_secs, extract(epoch FROM created_at)::float8, languages, days_off FROM goals
             WHERE user_id = $1 ORDER BY array_position(ARRAY['day', 'week', 'month'], period), project NULLS FIRST, id",
            &[&user_id],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| Target {
            id: r.get(0),
            period: r.get(1),
            // A project merged since the goal was set is followed to where it went.
            project: r.get::<_, Option<String>>(2).map(|p| aliases::canonical(&map, &p).to_string()),
            target_s: r.get::<_, i32>(3).into(),
            made: r.get(4),
            languages: r.get(5),
            days_off: r.get(6),
        })
        .collect())
}

/// The past periods of one kind before the one `today` is in, oldest first.
fn past(period: &str, today: NaiveDate) -> Vec<(NaiveDate, NaiveDate)> {
    let back = |days: u64| today.checked_sub_days(Days::new(days)).unwrap_or(today);
    match period {
        "day" => (1..=u64::from(PAST_DAYS)).rev().map(|i| (back(i), back(i))).collect(),
        "week" => {
            let monday = totals::monday_of(today);
            (1..=u64::from(PAST_WEEKS))
                .rev()
                .filter_map(|i| monday.checked_sub_days(Days::new(7 * i)))
                .map(|from| (from, from.checked_add_days(Days::new(6)).unwrap_or(from)))
                .collect()
        }
        _ => {
            let month = month_of(today);
            (1..=PAST_MONTHS)
                .rev()
                .filter_map(|i| month.checked_sub_months(Months::new(i)))
                .filter_map(|from| Some((from, from.checked_add_months(Months::new(1))?.pred_opt()?)))
                .collect()
        }
    }
}

async fn history_body(st: &St, s: Option<Session>) -> Res<Value> {
    let u = signed(s)?.user;
    let tz = u.tz();
    let at = now();
    let today = local_day(tz, at);
    let targets = targets(st, u.id).await?;
    let from = targets.iter().filter_map(|t| past(&t.period, today).first().map(|p| p.0)).min();
    let (days, languages) = match (from, today.pred_opt()) {
        (Some(from), Some(yesterday)) => (
            totals::days_by(st, u.id, tz, from, yesterday, at).await?,
            language_days(st, u.id, tz, &targets, from, yesterday, at).await?,
        ),
        _ => (ByDay::new(), BTreeMap::new()),
    };
    let goals: Vec<Value> = targets
        .iter()
        .map(|t| {
            let made = local_day(tz, t.made);
            let periods: Vec<Value> = past(&t.period, today)
                .into_iter()
                // Nothing was aimed at before the goal was made.
                .filter(|(_, to)| *to >= made)
                .map(|(from, to)| {
                    let done_s = done(t, &days, &languages, from, to);
                    let result = if t.period == "day" && is_off(&t.days_off, from) {
                        "off"
                    } else if done_s >= t.target_s as f64 {
                        "hit"
                    } else {
                        "miss"
                    };
                    json!({ "from": from.to_string(), "to": to.to_string(), "done_s": done_s, "result": result })
                })
                .collect();
            json!({ "id": t.id, "period": t.period, "project": t.project, "languages": t.languages, "days_off": t.days_off,
                "target_s": t.target_s, "periods": periods })
        })
        .collect();
    Ok(json!({ "today": today.to_string(), "timezone": tz.name(), "goals": goals }))
}

/// `GET /api/app/goals/history`.
pub async fn history(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(history_body(&st, s).await)
}

async fn list_body(st: &St, s: Option<Session>) -> Res<Value> {
    let u = signed(s)?.user;
    let tz = u.tz();
    let (goals, counted) = progress(st, u.id, tz, now()).await?;
    let projects: Vec<String> = st
        .pool
        .get()
        .await?
        .query(&format!("SELECT p.id FROM {} p ORDER BY p.last_seen DESC, p.id", canon_projects!()), &[&u.id])
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    let offered: BTreeSet<String> = st
        .pool
        .get()
        .await?
        .query(
            "SELECT DISTINCT language FROM heartbeats WHERE user_id = $1 AND time >= $2 AND language <> ''",
            &[&u.id, &(now() - OFFERED_DAYS * 86_400.0)],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    Ok(json!({
        "goals": goals, "projects": projects, "languages": offered, "limit": MAX_GOALS, "timezone": tz.name(),
        "today": counted.today.to_string(), "week_from": counted.monday.to_string(),
    }))
}

pub async fn list(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(list_body(&st, s).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetRequest {
    period: String,
    #[serde(default)]
    project: Option<String>,
    /// All languages when empty. Part of which goal this is.
    #[serde(default)]
    languages: Vec<String>,
    /// Daily goals only. Left as they are when absent.
    #[serde(default)]
    days_off: Option<Vec<i16>>,
    target_minutes: i64,
    csrf: String,
}

/// Sets the target for one period, project and set of languages, replacing the one there was.
async fn set_body(st: &St, s: Option<Session>, req: SetRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let user_id = s.user.id;
    let bad = |m: &str| err(StatusCode::BAD_REQUEST, m);
    let most = match req.period.as_str() {
        "day" => 24 * 60,
        "week" => 7 * 24 * 60,
        "month" => 31 * 24 * 60,
        _ => return Err(bad("Choose day, week or month.")),
    };
    if !(1..=most).contains(&req.target_minutes) {
        return Err(bad("The target must be between a minute and the whole period."));
    }
    let secs = (req.target_minutes * 60) as i32;
    let languages: Vec<String> = req.languages.iter().map(|l| clean(l, 64)).filter(|l| !l.is_empty()).collect::<BTreeSet<_>>().into_iter().collect();
    if languages.len() > MAX_LANGUAGES {
        return Err(bad("Choose up to 10 languages."));
    }
    let days_off: Option<Vec<i16>> = req.days_off.map(|d| d.into_iter().collect::<BTreeSet<_>>().into_iter().collect());
    if let Some(off) = &days_off {
        if off.iter().any(|d| !(1..=7).contains(d)) {
            return Err(bad("Days off are 1 for Monday to 7 for Sunday."));
        }
        if !off.is_empty() && req.period != "day" {
            return Err(bad("Only a daily goal has days off."));
        }
        if off.len() == 7 {
            return Err(bad("Leave at least one day."));
        }
    }
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Locked so two requests at once can't both fit under the limit.
    tx.query_one("SELECT id FROM users WHERE id = $1 FOR UPDATE", &[&user_id]).await?;
    let project = match req.project.filter(|p| !p.is_empty()) {
        None => None,
        Some(name) => {
            let map = aliases::map(&tx, user_id).await?;
            let name = aliases::canonical(&map, &name).to_string();
            tx.query_opt(&format!("SELECT 1 FROM {} p WHERE p.id = $2", canon_projects!()), &[&user_id, &name])
                .await?
                .ok_or_else(|| bad("No such project."))?;
            Some(name)
        }
    };
    let changed = tx
        .execute(
            "UPDATE goals SET target_secs = $5, days_off = COALESCE($6, days_off)
             WHERE user_id = $1 AND period = $2 AND project IS NOT DISTINCT FROM $3 AND languages = $4",
            &[&user_id, &req.period, &project, &languages, &secs, &days_off],
        )
        .await?;
    if changed == 0 {
        let count: i64 = tx.query_one("SELECT count(*) FROM goals WHERE user_id = $1", &[&user_id]).await?.get(0);
        if count >= MAX_GOALS {
            return Err(err(StatusCode::CONFLICT, &format!("You can have up to {MAX_GOALS} goals. Remove one to add another.")));
        }
        tx.execute(
            "INSERT INTO goals (user_id, period, project, languages, target_secs, days_off) VALUES ($1, $2, $3, $4, $5, $6)",
            &[&user_id, &req.period, &project, &languages, &secs, &days_off.unwrap_or_default()],
        )
        .await?;
    }
    tx.commit().await?;
    Ok(json!({ "ok": true }))
}

pub async fn set(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<SetRequest>) -> Response {
    reply(set_body(&st, s, req).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteRequest {
    id: i64,
    csrf: String,
}

async fn delete_body(st: &St, s: Option<Session>, req: DeleteRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let gone = st.pool.get().await?.execute("DELETE FROM goals WHERE id = $1 AND user_id = $2", &[&req.id, &s.user.id]).await?;
    if gone == 0 {
        return Err(err(StatusCode::NOT_FOUND, "no such goal"));
    }
    Ok(json!({ "ok": true }))
}

pub async fn delete(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<DeleteRequest>) -> Response {
    reply(delete_body(&st, s, req).await)
}

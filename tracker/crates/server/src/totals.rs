//! Counted time by project, read the way the dashboard reads it: today from the stored intervals, as its headline is,
//! and earlier days from the materialized daily totals. Goals and the Slack reply use this, so their figures agree.
//! Agent runtime is never part of it.

use std::collections::BTreeMap;

use chrono::{Datelike, Days, NaiveDate};
use chrono_tz::Tz;

use crate::api::stats::load_carved;
use crate::credit::{day_start, local_day};
use crate::util::Res;
use crate::St;

/// Seconds by project; "" is time with no project.
pub type ByProject = BTreeMap<String, f64>;

pub struct Counted {
    pub today: NaiveDate,
    /// The Monday of this week.
    pub monday: NaiveDate,
    pub day: ByProject,
    pub week: ByProject,
}

/// The counted total, of one project or of all.
pub fn of(by: &ByProject, project: Option<&str>) -> f64 {
    match project {
        Some(p) => by.get(p).copied().unwrap_or(0.0),
        None => by.values().sum(),
    }
}

async fn stored_days(st: &St, user_id: i64, from: NaiveDate, to: NaiveDate) -> Res<ByProject> {
    let c = st.pool.get().await?;
    let rows = c
        .query(
            "SELECT project, sum(seconds)::float8 FROM user_days
             WHERE user_id = $1 AND day >= $2 AND day <= $3 AND class <> 'agent' GROUP BY project",
            &[&user_id, &from, &to],
        )
        .await?;
    Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
}

/// The Monday of the week `day` is in.
pub fn monday_of(day: NaiveDate) -> NaiveDate {
    day.checked_sub_days(Days::new(day.weekday().num_days_from_monday().into())).unwrap_or(day)
}

/// Today's counted seconds by project and class.
pub async fn today_by(st: &St, user_id: i64, tz: Tz, now: f64) -> Res<BTreeMap<(String, String), f64>> {
    let today = local_day(tz, now);
    let start = day_start(tz, today);
    let end = today.succ_opt().map_or(start + 86_400.0, |next| day_start(tz, next));
    let mut by = BTreeMap::new();
    for span in load_carved(st, user_id, start, (now + 60.0).min(end)).await? {
        if span.class != "agent" {
            *by.entry((span.project.unwrap_or_default(), span.class)).or_default() += span.end - span.start;
        }
    }
    // An older upload may have totals and no intervals, as the dashboard allows for.
    if by.is_empty() {
        let c = st.pool.get().await?;
        let rows = c
            .query(
                "SELECT project, class, sum(seconds)::float8 FROM user_days
                 WHERE user_id = $1 AND day = $2 AND class <> 'agent' GROUP BY project, class",
                &[&user_id, &today],
            )
            .await?;
        by = rows.iter().map(|r| ((r.get(0), r.get(1)), r.get(2))).collect();
    }
    Ok(by)
}

/// Counted seconds by day, then by project and class.
pub type ByDay = BTreeMap<NaiveDate, BTreeMap<(String, String), f64>>;

/// The days `from` through `to`, none after today: earlier days from the daily totals, today as the dashboard has it.
pub async fn days_by(st: &St, user_id: i64, tz: Tz, from: NaiveDate, to: NaiveDate, now: f64) -> Res<ByDay> {
    let today = local_day(tz, now);
    // Read before a connection is held: it takes its own.
    let live = if (from..=to).contains(&today) { today_by(st, user_id, tz, now).await? } else { BTreeMap::new() };
    let c = st.pool.get().await?;
    let rows = c
        .query(
            "SELECT day, project, class, sum(seconds)::float8 FROM user_days
             WHERE user_id = $1 AND day >= $2 AND day <= $3 AND class <> 'agent' GROUP BY day, project, class",
            &[&user_id, &from, &to.min(today)],
        )
        .await?;
    let mut days = ByDay::new();
    for r in &rows {
        days.entry(r.get(0)).or_default().insert((r.get(1), r.get(2)), r.get(3));
    }
    if !live.is_empty() {
        days.insert(today, live);
    }
    Ok(days)
}

/// Calls `f` with each local day's part of the stretch from `a` to `end`.
pub fn each_day(tz: Tz, mut a: f64, end: f64, mut f: impl FnMut(NaiveDate, f64, f64)) {
    while a < end {
        let day = local_day(tz, a);
        let next = day.succ_opt().map_or(end, |next| day_start(tz, next));
        let b = if next > a { end.min(next) } else { end };
        f(day, a, b);
        a = b;
    }
}

/// `now` is a parameter so tests can pick the time.
pub async fn counted(st: &St, user_id: i64, tz: Tz, now: f64) -> Res<Counted> {
    let today = local_day(tz, now);
    let monday = monday_of(today);
    let mut day = ByProject::new();
    for ((project, _), secs) in today_by(st, user_id, tz, now).await? {
        *day.entry(project).or_default() += secs;
    }
    let mut week = match today.pred_opt().filter(|_| today > monday) {
        Some(yesterday) => stored_days(st, user_id, monday, yesterday).await?,
        None => ByProject::new(),
    };
    for (project, secs) in &day {
        *week.entry(project.clone()).or_default() += secs;
    }
    Ok(Counted { today, monday, day, week })
}

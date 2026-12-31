//! One week beside the one before: counted time, days, the best day, the top project, goals and the streak. Only the
//! owner reads it. It is worked out from the daily totals when asked (today as the dashboard works it out), and nothing
//! is stored for it. Weeks start on Monday, in the account's timezone.

use std::collections::BTreeMap;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use chrono::{Days, NaiveDate};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize, Serializer};

use super::app::{reply, signed};
use super::goals::targets;
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::local_day;
use crate::streak;
use crate::util::{err, now, Res};
use crate::{totals, St};

/// A day with less than this counted is not a day worked: it would show as 0m.
const WORKED_SECONDS: f64 = 60.0;

/// Counted seconds by day, then by project and class.
type ByDay = BTreeMap<NaiveDate, BTreeMap<(String, String), f64>>;

fn text<S: Serializer>(date: &NaiveDate, s: S) -> Result<S::Ok, S::Error> {
    s.collect_str(date)
}

fn some_text<S: Serializer>(date: &Option<NaiveDate>, s: S) -> Result<S::Ok, S::Error> {
    match date {
        Some(date) => s.collect_str(date),
        None => s.serialize_none(),
    }
}

#[derive(Serialize)]
pub struct Kind {
    pub kind: String,
    pub seconds: f64,
}

#[derive(Serialize)]
pub struct Day {
    #[serde(serialize_with = "text")]
    pub date: NaiveDate,
    pub counted_s: f64,
    pub kinds: Vec<Kind>,
}

#[derive(Serialize)]
pub struct Best {
    #[serde(serialize_with = "text")]
    pub date: NaiveDate,
    pub counted_s: f64,
}

#[derive(Serialize)]
pub struct Top {
    pub project: String,
    pub counted_s: f64,
}

#[derive(Serialize)]
pub struct Sum {
    pub counted_s: f64,
    pub days_worked: u32,
    /// The earliest of equals.
    pub best: Option<Best>,
    /// Time with no project is nobody's.
    pub top: Option<Top>,
}

#[derive(Serialize)]
pub struct Goal {
    pub id: i64,
    pub period: String,
    pub project: Option<String>,
    pub target_s: i64,
    /// Set this week, on this day.
    #[serde(serialize_with = "some_text")]
    pub made: Option<NaiveDate>,
    /// A weekly goal's counted time in the week.
    pub done_s: f64,
    /// A daily goal's days, of those compared, with at least the target.
    pub reached_days: u32,
}

#[derive(Serialize)]
pub struct Week {
    #[serde(serialize_with = "text")]
    pub from: NaiveDate,
    #[serde(serialize_with = "text")]
    pub to: NaiveDate,
    #[serde(serialize_with = "text")]
    pub today: NaiveDate,
    pub timezone: &'static str,
    /// Whether today is in it.
    pub running: bool,
    /// The first day with counted time on the account.
    #[serde(serialize_with = "some_text")]
    pub first_day: Option<NaiveDate>,
    /// Days of this week that have begun, and of the week before that they are compared with.
    pub compared_days: u32,
    pub days: Vec<Day>,
    pub total: Sum,
    /// The same number of days of the week before. None when the account had counted nothing by then.
    pub previous: Option<Sum>,
    /// Days in a row with at least 15 minutes: now in the running week, else as the week ended.
    pub streak: u32,
    pub goals: Vec<Goal>,
    /// Goals made after this week ended, which are left out of it.
    pub later_goals: u32,
}

fn add(date: NaiveDate, days: u32) -> NaiveDate {
    date.checked_add_days(Days::new(days.into())).unwrap_or(date)
}

fn total_of(by: Option<&BTreeMap<(String, String), f64>>, project: Option<&str>) -> f64 {
    by.map_or(0.0, |by| by.iter().filter(|((p, _), _)| project.is_none_or(|wanted| p == wanted)).map(|(_, s)| s).sum())
}

fn sum_of(days: &ByDay, from: NaiveDate, count: u32) -> Sum {
    let mut sum = Sum { counted_s: 0.0, days_worked: 0, best: None, top: None };
    let mut projects: BTreeMap<&str, f64> = BTreeMap::new();
    for date in (0..count).map(|i| add(from, i)) {
        let secs = total_of(days.get(&date), None);
        sum.counted_s += secs;
        if secs >= WORKED_SECONDS {
            sum.days_worked += 1;
            if sum.best.as_ref().is_none_or(|best| secs > best.counted_s) {
                sum.best = Some(Best { date, counted_s: secs });
            }
        }
        for ((project, _), s) in days.get(&date).into_iter().flatten() {
            if !project.is_empty() {
                *projects.entry(project).or_default() += s;
            }
        }
    }
    // The first by name of equals.
    for (project, counted_s) in projects {
        if counted_s >= WORKED_SECONDS && sum.top.as_ref().is_none_or(|top| counted_s > top.counted_s) {
            sum.top = Some(Top { project: project.to_string(), counted_s });
        }
    }
    sum
}

/// The week `day` is in, as it stands at `at`. `at` is a parameter so tests can pick the time.
pub async fn week(st: &St, user_id: i64, tz: Tz, day: NaiveDate, at: f64) -> Res<Week> {
    let today = local_day(tz, at);
    let from = totals::monday_of(day);
    let to = add(from, 6);
    let running = from == totals::monday_of(today);
    let compared_days = if running { (today - from).num_days() as u32 + 1 } else { 7 };
    let before = from.checked_sub_days(Days::new(7)).unwrap_or(from);

    // Read before a connection is held: it takes its own.
    let live = if running { totals::today_by(st, user_id, tz, at).await? } else { BTreeMap::new() };
    let c = st.pool.get().await?;
    let rows = c
        .query(
            "SELECT day, project, class, sum(seconds)::float8 FROM user_days
             WHERE user_id = $1 AND day >= $2 AND day <= $3 AND class <> 'agent' GROUP BY day, project, class",
            &[&user_id, &before, &to.min(today)],
        )
        .await?;
    let mut days = ByDay::new();
    for r in &rows {
        days.entry(r.get(0)).or_default().insert((r.get(1), r.get(2)), r.get(3));
    }
    let mut first_day: Option<NaiveDate> = c
        .query_one("SELECT min(day) FROM user_days WHERE user_id = $1 AND class <> 'agent' AND seconds > 0", &[&user_id])
        .await?
        .get(0);
    if !live.is_empty() {
        first_day = Some(first_day.map_or(today, |first| first.min(today)));
        days.insert(today, live);
    }

    let streak = if running {
        streak::current(&c, user_id, today).await?
    } else {
        streak::at_end_of(&c, user_id, to).await?
    };
    drop(c);

    let mut goals = Vec::new();
    let mut later_goals = 0;
    for t in targets(st, user_id).await? {
        let made = local_day(tz, t.made);
        if made > to {
            later_goals += 1;
            continue;
        }
        let of = |date: NaiveDate| total_of(days.get(&date), t.project.as_deref());
        let dates = (0..compared_days).map(|i| add(from, i));
        let target = t.target_s as f64;
        goals.push(Goal {
            id: t.id,
            made: (made >= from).then_some(made),
            done_s: dates.clone().map(of).sum(),
            reached_days: dates.filter(|d| of(*d) >= target).count() as u32,
            period: t.period,
            project: t.project,
            target_s: t.target_s,
        });
    }

    let previous = first_day.filter(|first| *first <= add(before, compared_days - 1)).map(|_| sum_of(&days, before, compared_days));
    let shown = (0..7)
        .map(|i| {
            let date = add(from, i);
            let mut kinds: BTreeMap<&str, f64> = BTreeMap::new();
            for ((_, class), secs) in days.get(&date).into_iter().flatten() {
                *kinds.entry(class).or_default() += secs;
            }
            Day { date, counted_s: total_of(days.get(&date), None), kinds: kinds.into_iter().map(|(kind, seconds)| Kind { kind: kind.to_string(), seconds }).collect() }
        })
        .collect();
    Ok(Week {
        from,
        to,
        today,
        timezone: tz.name(),
        running,
        first_day,
        compared_days,
        days: shown,
        total: sum_of(&days, from, compared_days),
        previous,
        streak,
        goals,
        later_goals,
    })
}

#[derive(Deserialize)]
pub struct WeekQ {
    /// Any day of the week wanted; this week unless given.
    week: Option<String>,
}

async fn body(st: &St, s: Option<Session>, q: WeekQ) -> Res<Week> {
    let u = signed(s)?.user;
    let tz = u.tz();
    let at = now();
    let today = local_day(tz, at);
    let day = match q.week.as_deref().filter(|d| !d.is_empty()) {
        None => today,
        Some(d) => NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| err(StatusCode::BAD_REQUEST, "Choose a week by a date as YYYY-MM-DD."))?,
    };
    if day < NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid epoch") || totals::monday_of(day) > today {
        return Err(err(StatusCode::BAD_REQUEST, "Choose a week from 1970 through this one."));
    }
    week(st, u.id, tz, day, at).await
}

/// `GET /api/app/week`: the signed-in person's own.
pub async fn get(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<WeekQ>) -> Response {
    reply(body(&st, s, q).await)
}

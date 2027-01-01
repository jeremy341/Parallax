//! Levels and milestones, worked out from what is stored when asked. Level n is reached at n x n counted hours, overall
//! and in each language. Only the owner reads them.

use std::collections::BTreeMap;

use axum::extract::State;
use axum::response::Response;
use chrono::NaiveDate;
use chrono_tz::Tz;
use serde_json::{json, Value};

use super::app::{reply, signed};
use super::recap::{language_runs, stretches};
use crate::aliases::canon_commits;
use crate::api::stats::overlap;
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::{day_start, local_day};
use crate::streak::{self, DAY_SECONDS};
use crate::totals::{self, ByDay};
use crate::util::{now, Res};
use crate::St;

const HOUR: f64 = 3600.0;
const HOURS: &[u32] = &[1, 10, 50, 100, 250, 500, 1000];
const STREAKS: &[u32] = &[7, 14, 30, 90, 365];
const PROJECTS: &[u32] = &[5, 20];
const LANGUAGES: u32 = 5;
/// Sums of fractions of seconds fall a hair short.
const SLACK: f64 = 1e-3;

/// Seconds on each day, oldest first.
type Daily = BTreeMap<NaiveDate, f64>;

/// The first day the running total was at least `secs`.
fn reached(days: &Daily, secs: f64) -> Option<NaiveDate> {
    let mut total = 0.0;
    days.iter().find_map(|(date, s)| {
        total += s;
        (total >= secs - SLACK).then_some(*date)
    })
}

fn level_of(seconds: f64) -> u32 {
    ((seconds + SLACK) / HOUR).sqrt().floor() as u32
}

fn needs(level: u32) -> f64 {
    f64::from(level) * f64::from(level) * HOUR
}

fn level(days: &Daily) -> Value {
    let counted_s: f64 = days.values().sum();
    let level = level_of(counted_s);
    json!({
        "level": level, "counted_s": counted_s, "level_from_s": needs(level), "next_level_s": needs(level + 1),
        "reached_on": (level > 0).then(|| reached(days, needs(level))).flatten().map(|d| d.to_string()),
    })
}

/// The dates each thing reached its first hour, in order.
fn first_hours<'a>(things: impl Iterator<Item = &'a Daily>) -> Vec<NaiveDate> {
    let mut dates: Vec<NaiveDate> = things.filter_map(|days| reached(days, HOUR)).collect();
    dates.sort();
    dates
}

fn milestone(kind: &str, target: u32, value: f64, on: Option<NaiveDate>) -> Value {
    json!({ "id": format!("{kind}-{target}"), "kind": kind, "target": target, "value": value, "reached_on": on.map(|d| d.to_string()) })
}

/// `now` is a parameter so tests can pick the time.
pub async fn levels(st: &St, user_id: i64, tz: Tz, at: f64) -> Res<Value> {
    let today = local_day(tz, at);
    let stored: ByDay = totals::days_by(st, user_id, tz, NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid epoch"), today, at).await?;
    let mut overall = Daily::new();
    let mut projects: BTreeMap<&str, Daily> = BTreeMap::new();
    for (date, by) in &stored {
        for ((project, _), secs) in by {
            *overall.entry(*date).or_default() += secs;
            if !project.is_empty() {
                *projects.entry(project).or_default().entry(*date).or_default() += secs;
            }
        }
    }

    let mut languages: BTreeMap<String, Daily> = BTreeMap::new();
    if let Some(first) = overall.keys().next() {
        let (lo, hi) = (day_start(tz, *first), at + 60.0);
        let (credited, reports) = tokio::try_join!(stretches(st, user_id, lo, hi), language_runs(st, user_id, lo, hi))?;
        for ((from, to), language) in reports {
            totals::each_day(tz, from.max(lo), to.min(hi), |day, a, b| {
                let secs = overlap(&credited, a, b);
                if secs > 0.0 {
                    *languages.entry(language.clone()).or_default().entry(day).or_default() += secs;
                }
            });
        }
    }

    let c = st.pool.get().await?;
    let first_commit: Option<f64> = c.query_one(&format!("SELECT min(c.ts) FROM {} c", canon_commits!()), &[&user_id]).await?.get(0);
    let current_streak = streak::current(&c, user_id, today).await?;
    drop(c);

    let total: f64 = overall.values().sum();
    // Each day a run of worked days got longer than any before.
    let mut records: Vec<(u32, NaiveDate)> = Vec::new();
    let (mut run, mut best, mut last) = (0, 0, None::<NaiveDate>);
    for (date, secs) in &overall {
        if *secs < DAY_SECONDS {
            continue;
        }
        run = if last.and_then(|l| l.succ_opt()) == Some(*date) { run + 1 } else { 1 };
        last = Some(*date);
        if run > best {
            best = run;
            records.push((run, *date));
        }
    }

    let mut milestones: Vec<Value> =
        HOURS.iter().map(|h| milestone("hours", *h, total / HOUR, reached(&overall, f64::from(*h) * HOUR))).collect();
    milestones.extend(STREAKS.iter().map(|n| milestone("streak", *n, f64::from(best), records.iter().find(|r| r.0 >= *n).map(|r| r.1))));
    let commit_day = first_commit.map(|ts| local_day(tz, ts));
    milestones.push(milestone("commit", 1, f64::from(u8::from(commit_day.is_some())), commit_day));
    let made = first_hours(projects.values());
    milestones.extend(PROJECTS.iter().map(|n| milestone("projects", *n, made.len() as f64, made.get(*n as usize - 1).copied())));
    let spoken = first_hours(languages.values());
    milestones.push(milestone("languages", LANGUAGES, spoken.len() as f64, spoken.get(LANGUAGES as usize - 1).copied()));

    let mut overall_level = level(&overall);
    overall_level["levels"] = (1..=level_of(total))
        .filter_map(|n| Some(json!({ "level": n, "reached_on": reached(&overall, needs(n))?.to_string() })))
        .collect();
    let mut by_language: Vec<(String, Daily)> = languages.into_iter().collect();
    by_language.sort_by(|a, b| b.1.values().sum::<f64>().total_cmp(&a.1.values().sum()).then_with(|| a.0.cmp(&b.0)));
    let by_language: Vec<Value> = by_language
        .iter()
        .map(|(name, days)| {
            let mut row = level(days);
            row["language"] = json!(name);
            row
        })
        .collect();

    Ok(json!({
        "today": today.to_string(), "timezone": tz.name(), "overall": overall_level, "languages": by_language,
        "milestones": milestones, "streak_days": current_streak, "longest_streak_days": best,
    }))
}

async fn body(st: &St, s: Option<Session>) -> Res<Value> {
    let u = signed(s)?.user;
    levels(st, u.id, u.tz(), now()).await
}

/// `GET /api/app/levels`.
pub async fn get(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(body(&st, s).await)
}

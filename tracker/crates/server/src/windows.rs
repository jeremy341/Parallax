//! What a person ticked on the consent page: projects and dates a program's server may read. Nothing of theirs outside
//! these is given to it.

use std::collections::{BTreeSet, HashSet};

use chrono::{Days, NaiveDate};
use deadpool_postgres::GenericClient;
use serde::Serialize;

use crate::aliases;
use crate::util::Res;

/// The most days one window, or one read, can span.
pub const DAYS_MAX: i64 = 366;
pub const PROJECTS_MAX: usize = 50;

fn day<S: serde::Serializer>(d: &NaiveDate, s: S) -> Result<S::Ok, S::Error> {
    s.collect_str(d)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Window {
    pub projects: Vec<String>,
    #[serde(serialize_with = "day")]
    pub start: NaiveDate,
    #[serde(serialize_with = "day")]
    pub end: NaiveDate,
}

/// The windows of a connection, as the projects are called now. A project since hidden is left out.
pub async fn load(c: &deadpool_postgres::Client, grant: i64, user_id: i64) -> Res<Vec<Window>> {
    let map = aliases::map(c, user_id).await?;
    let hidden: HashSet<String> =
        c.query("SELECT id FROM projects WHERE user_id = $1 AND hidden", &[&user_id]).await?.iter().map(|r| r.get(0)).collect();
    let rows = c.query("SELECT projects, from_day, to_day FROM grant_windows WHERE grant_id = $1 ORDER BY id", &[&grant]).await?;
    Ok(rows
        .iter()
        .filter_map(|r| {
            let stored: Vec<String> = r.get(0);
            let now: BTreeSet<String> = stored.iter().map(|p| aliases::canonical(&map, p).to_string()).collect();
            let projects: Vec<String> = now.into_iter().filter(|p| !hidden.contains(p)).collect();
            (!projects.is_empty()).then(|| Window { projects, start: r.get(1), end: r.get(2) })
        })
        .collect())
}

/// Whether every day from `start` to `end` of this project lies in some window.
pub fn covers(windows: &[Window], project: &str, start: NaiveDate, end: NaiveDate) -> bool {
    let mut day = start;
    while day <= end {
        let reaches = windows.iter().filter(|w| w.start <= day && day <= w.end && w.projects.iter().any(|p| p == project)).map(|w| w.end).max();
        match reaches.and_then(|last| last.checked_add_days(Days::new(1))) {
            Some(next) => day = next,
            None => return false,
        }
    }
    true
}

/// The projects allowed for every day from `start` to `end`.
pub fn projects(windows: &[Window], start: NaiveDate, end: NaiveDate) -> Vec<String> {
    let all: BTreeSet<&String> = windows.iter().flat_map(|w| &w.projects).collect();
    all.into_iter().filter(|p| covers(windows, p, start, end)).cloned().collect()
}

/// Gives a new connection what the working one before it was allowed, so allowing more never takes away.
pub async fn carry(c: &impl GenericClient, user_id: i64, program_id: i64, grant: i64) -> Res<()> {
    c.execute(
        "INSERT INTO grant_windows (grant_id, projects, from_day, to_day, window_terms)
         SELECT $3, w.projects, w.from_day, w.to_day, w.window_terms FROM grant_windows w JOIN app_grants g ON g.id = w.grant_id
         WHERE g.user_id = $1 AND g.program_id = $2 AND g.id <> $3 AND g.revoked_at IS NULL AND g.expires_at > now()
           AND g.token_hash IS NOT NULL ORDER BY w.id",
        &[&user_id, &program_id, &grant],
    )
    .await?;
    Ok(())
}

/// Records a window the person ticked.
pub async fn add(c: &impl GenericClient, grant: i64, w: &Window) -> Res<()> {
    c.execute(
        "INSERT INTO grant_windows (grant_id, projects, from_day, to_day) VALUES ($1, $2, $3, $4)",
        &[&grant, &w.projects, &w.start, &w.end],
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_is_covered_only_when_every_day_of_it_is() {
        let day = |d: u32| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        let window = |p: &str, a, b| Window { projects: vec![p.into()], start: day(a), end: day(b) };
        let windows = [window("a", 1, 5), window("a", 4, 10), window("b", 1, 3), window("a", 12, 20)];
        assert!(covers(&windows, "a", day(2), day(10)), "two that overlap");
        assert!(!covers(&windows, "a", day(9), day(12)), "the 11th is missing");
        assert!(!covers(&windows, "b", day(1), day(4)));
        assert!(!covers(&windows, "c", day(1), day(1)));
        assert_eq!(projects(&windows, day(1), day(3)), ["a", "b"]);
    }
}

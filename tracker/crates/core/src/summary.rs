//! Short figures from this computer's own log: time per day and per project, for the terminal, the tray, the popup and
//! the editor. Counted by the same rule as everything else, so nothing here changes a total.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::path::Path;

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::credit::{total_credit_secs, Credit, Rule};
use crate::day;
use crate::event::Event;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Day {
    pub date: NaiveDate,
    pub secs: f64,
    /// Time with no project is under `None`.
    pub projects: BTreeMap<Option<String>, f64>,
    /// The project of the latest counted time.
    pub last: Option<String>,
}

impl Day {
    fn of(date: NaiveDate, credits: &[Credit]) -> Day {
        let mut projects: BTreeMap<Option<String>, f64> = BTreeMap::new();
        for c in credits {
            *projects.entry(c.project.clone()).or_default() += c.end - c.start;
        }
        let last = credits.iter().filter(|c| c.project.is_some()).max_by(|a, b| a.end.total_cmp(&b.end)).and_then(|c| c.project.clone());
        Day { date, secs: total_credit_secs(credits), projects, last }
    }

    /// Counts `date` from events that `day::around` would give for it.
    pub fn count(events: &[Event], date: NaiveDate) -> Day {
        Day::of(date, &day::clip(Rule::CURRENT.apply(events), date))
    }
}

/// Every day from `from` to `to`, each journal file read once and the days counted side by side.
pub fn days(dir: &Path, from: NaiveDate, to: NaiveDate) -> io::Result<Vec<Day>> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    let mut files: HashMap<NaiveDate, Vec<Event>> = HashMap::new();
    let mut out = Vec::new();
    let mut dates = from.iter_days().take_while(|d| *d <= to).peekable();
    while dates.peek().is_some() {
        // A few days at a time, so a long range never holds the whole log.
        let batch: Vec<NaiveDate> = dates.by_ref().take(threads).collect();
        let (first, last) = (batch[0] - chrono::Days::new(2), batch[batch.len() - 1] + chrono::Days::new(1));
        files.retain(|day, _| *day >= first);
        for day in first.iter_days().take_while(|d| *d <= last) {
            if let std::collections::hash_map::Entry::Vacant(slot) = files.entry(day) {
                slot.insert(day::journal(dir, day)?);
            }
        }
        let files = &files;
        std::thread::scope(|scope| {
            let counting: Vec<_> = batch
                .iter()
                .map(|&date| {
                    scope.spawn(move || {
                        day::assemble(date, |day| Ok(files.get(&day).cloned().unwrap_or_default()))
                            .map(|events| Day::count(&events, date))
                    })
                })
                .collect();
            for day in counting {
                out.push(day.join().expect("counting a day")?);
            }
            io::Result::Ok(())
        })?;
    }
    Ok(out)
}

/// The Monday `date`'s week starts on, as the dashboard has it.
pub fn monday_of(date: NaiveDate) -> NaiveDate {
    date - chrono::Days::new(u64::from(date.weekday().num_days_from_monday()))
}

/// The projects of these days, most time first. Time with no project is not one.
pub fn ranked<'a>(days: impl IntoIterator<Item = &'a Day>) -> Vec<(String, f64)> {
    let mut sum: BTreeMap<&str, f64> = BTreeMap::new();
    for day in days {
        for (project, secs) in &day.projects {
            if let Some(project) = project {
                *sum.entry(project).or_default() += secs;
            }
        }
    }
    let mut out: Vec<(String, f64)> = sum.into_iter().map(|(p, s)| (p.to_string(), s)).collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

/// The projects hidden on the account, as the server last said. The tracker keeps them here.
pub const HIDDEN_FILE: &str = "hidden-projects.json";

/// Project names that are not shown where someone else may see the screen: the tray, the popup, the editor and the
/// status line. `excluded` is [`crate::exclude::Exclusions::project_ids`].
pub fn private_projects(dir: &Path, excluded: &HashSet<String>) -> HashSet<String> {
    let mut hidden: HashSet<String> =
        std::fs::read(dir.join(HIDDEN_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    hidden.extend(excluded.iter().cloned());
    hidden
}

/// What `parallax statusline` prints from. The tracker writes it while it runs, so the command reads one small file.
pub const STATUSLINE_FILE: &str = "statusline.json";
/// The tracker writes at least this often; an older file is from a tracker that has stopped.
pub const STATUSLINE_FRESH_SECS: f64 = 90.0;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StatusLine {
    pub written_at: f64,
    /// The local day the figures are for.
    pub date: String,
    pub today_secs: f64,
    pub project: Option<String>,
    #[serde(default)]
    pub project_secs: f64,
    #[serde(default)]
    pub paused_until: Option<f64>,
    #[serde(default)]
    pub tracking_off: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Class, Kind};

    #[test]
    fn days_counted_together_match_days_counted_alone() {
        let dir = std::env::temp_dir().join(format!("parallax-summary-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = NaiveDate::from_ymd_opt(2026, 11, 18).unwrap();
        for (i, project) in ["a/one", "a/two", "a/one"].iter().enumerate() {
            let date = first + chrono::Days::new(i as u64);
            let start = day::bounds(date).0 + 3600.0;
            let at = |t: f64, kind: Kind| Event::new(start + t, Some(project.to_string()), kind);
            let mut events = vec![at(0.0, Kind::Focus { class: Class::Editor, app: None })];
            events.extend((1..=5 + i).map(|m| at(60.0 * m as f64, Kind::Present { input: Some("fffffffffffffff".into()) })));
            let lines: String = events.iter().map(|e| serde_json::to_string(e).unwrap() + "\n").collect();
            std::fs::write(dir.join(format!("events-{date}.jsonl")), lines).unwrap();
        }
        let last = first + chrono::Days::new(2);
        let together = days(&dir, first, last).unwrap();
        assert_eq!(together.len(), 3);
        for d in &together {
            assert_eq!(*d, Day::count(&day::load(&dir, d.date).unwrap(), d.date));
            assert!(d.secs > 0.0);
        }
        let top = ranked(&together);
        assert_eq!(top[0].0, "a/one");
        assert_eq!(top.len(), 2);
        assert_eq!(together[1].last.as_deref(), Some("a/two"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_week_starts_on_monday() {
        let friday = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
        assert_eq!(monday_of(friday).to_string(), "2026-12-28");
        assert_eq!(monday_of(monday_of(friday)).to_string(), "2026-12-28");
    }

    #[test]
    fn excluded_and_hidden_projects_are_private() {
        let dir = std::env::temp_dir().join(format!("parallax-private-names-{}", std::process::id()));
        let secret = dir.join("secret");
        std::fs::create_dir_all(secret.join("nested").join(".git")).unwrap();
        std::fs::write(dir.join(HIDDEN_FILE), r#"["a/hidden"]"#).unwrap();
        std::fs::write(
            dir.join("project-ids.json"),
            serde_json::json!({ secret.join("gone").to_string_lossy(): { "id": "a/gone", "at": 1.0 } }).to_string(),
        )
        .unwrap();
        let ex = crate::exclude::Exclusions { roots: vec![secret] };
        let mut names: Vec<String> = private_projects(&dir, &ex.project_ids(&dir)).into_iter().collect();
        names.sort();
        assert_eq!(names, ["a/gone", "a/hidden", "nested"]);
        std::fs::remove_dir_all(&dir).ok();
    }
}

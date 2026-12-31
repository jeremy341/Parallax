//! Counted time for a submission: the counted seconds of the chosen projects in the chosen local days, without what
//! another live submission of the same person to the same program already holds.

use std::collections::{BTreeMap, HashSet};

use chrono::{Days, NaiveDate};
use chrono_tz::Tz;
use parallax_core::{total_secs, union, Interval};
use tokio_postgres::GenericClient;

use super::Stretch;
use crate::api::stats::carved;
use crate::credit::{day_start, local_day};
use crate::util::Res;

pub(super) fn intervals(stretches: &[Stretch]) -> Vec<Interval> {
    union(stretches.iter().map(|s| (s.start, s.end)).collect())
}

pub(super) fn secs(stretches: &[Stretch]) -> i64 {
    total_secs(&intervals(stretches)).floor() as i64
}

pub(super) fn range(tz: Tz, from: NaiveDate, to: NaiveDate) -> Interval {
    (day_start(tz, from), day_start(tz, to.checked_add_days(Days::new(1)).unwrap_or(to)))
}

/// The counted stretches of these projects. `projects` are canonical ids.
pub(super) async fn counted(c: &impl GenericClient, user_id: i64, projects: &[String], (start, end): Interval) -> Res<Vec<Stretch>> {
    let wanted: HashSet<&str> = projects.iter().map(String::as_str).collect();
    let mut out: Vec<Stretch> = carved(c, user_id, start, end)
        .await?
        .into_iter()
        .filter(|s| s.end > s.start)
        .filter_map(|s| {
            let project = s.project.filter(|p| wanted.contains(p.as_str()))?;
            Some(Stretch { start: s.start, end: s.end, kind: s.class, project })
        })
        .collect();
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    Ok(out)
}

/// Seconds for each local day, split at midnight, with the kinds of work in each.
pub(super) fn by_day(tz: Tz, stretches: &[Stretch]) -> BTreeMap<NaiveDate, (f64, BTreeMap<String, f64>)> {
    let mut days: BTreeMap<NaiveDate, (f64, BTreeMap<String, f64>)> = BTreeMap::new();
    for s in stretches {
        let mut t = s.start;
        while t < s.end {
            let day = local_day(tz, t);
            let next = day.checked_add_days(Days::new(1)).map_or(s.end, |d| day_start(tz, d));
            let cut = if next > t { s.end.min(next) } else { s.end };
            let entry = days.entry(day).or_default();
            entry.0 += cut - t;
            *entry.1.entry(s.kind.clone()).or_default() += cut - t;
            t = cut;
        }
    }
    days
}

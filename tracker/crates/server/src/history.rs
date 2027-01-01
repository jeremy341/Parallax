//! What a person deleted from their history (`api/history.rs`), and what that keeps out afterwards. Uploads, editor
//! heartbeats, token counts and imports all ask here, and credit worked out again is cut to it, so nothing deleted comes
//! back and its time is not given to anything else.

use std::collections::HashMap;

use anyhow::Result;
use chrono::NaiveDate;
use parallax_core::{union, Interval};
use tokio_postgres::GenericClient;

#[derive(Default)]
pub struct Erased {
    ranges: Vec<Interval>,
    /// Project id, and the moment up to which it was deleted.
    projects: HashMap<String, f64>,
    days: Vec<(NaiveDate, NaiveDate)>,
    /// Where credit may not be, and where agent time may not be.
    credit: Vec<Interval>,
    agent: Vec<Interval>,
}

/// What of `(start, end)` is outside `mask`, which is in order and does not overlap itself.
pub fn outside((mut start, end): Interval, mask: &[Interval]) -> Vec<Interval> {
    let mut out = Vec::new();
    let first = mask.partition_point(|m| m.1 <= start);
    for &(a, b) in &mask[first..] {
        if a >= end {
            break;
        }
        if a > start {
            out.push((start, a));
        }
        start = start.max(b);
    }
    if end > start {
        out.push((start, end));
    }
    out
}

impl Erased {
    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty() && self.projects.is_empty() && self.credit.is_empty() && self.agent.is_empty()
    }

    fn in_project(&self, ts: f64, project: Option<&str>) -> bool {
        project.and_then(|p| self.projects.get(p)).is_some_and(|until| ts < *until)
    }

    /// Whether something that happened at `ts` was deleted.
    pub fn gone(&self, ts: f64, project: Option<&str>) -> bool {
        self.in_project(ts, project) || self.ranges.iter().any(|&(a, b)| ts >= a && ts < b)
    }

    /// The same for an hour of token counts.
    pub fn hour_gone(&self, start: f64, project: &str) -> bool {
        self.in_project(start, Some(project)) || self.ranges.iter().any(|&(a, b)| start < b && start + 3600.0 > a)
    }

    /// The same for one day of one project, as an import has it.
    pub fn day_gone(&self, day: NaiveDate, project: &str, today_of: impl Fn(f64) -> NaiveDate) -> bool {
        self.days.iter().any(|&(a, b)| (a..=b).contains(&day))
            || self.projects.get(project).is_some_and(|until| day <= today_of(*until))
    }

    /// The parts of a stretch of credit that may be kept.
    pub fn credit(&self, (start, end): Interval, project: Option<&str>) -> Vec<Interval> {
        self.kept((start, end), project, &self.credit)
    }

    pub fn agent(&self, (start, end): Interval, project: Option<&str>) -> Vec<Interval> {
        self.kept((start, end), project, &self.agent)
    }

    fn kept(&self, (start, end): Interval, project: Option<&str>, mask: &[Interval]) -> Vec<Interval> {
        let start = project.and_then(|p| self.projects.get(p)).map_or(start, |until| start.max(*until));
        if end > start { outside((start, end), mask) } else { Vec::new() }
    }
}

pub async fn load(c: &impl GenericClient, user_id: i64) -> Result<Erased> {
    let rows = c
        .query("SELECT kind, project, start_ts, end_ts, from_day, to_day FROM deleted_history WHERE user_id = $1", &[&user_id])
        .await?;
    let mut out = Erased::default();
    for r in &rows {
        let (kind, end): (&str, f64) = (r.get(0), r.get(3));
        let start: Option<f64> = r.get(2);
        match (kind, start) {
            ("range", Some(start)) => {
                out.ranges.push((start, end));
                out.credit.push((start, end));
                out.agent.push((start, end));
                if let (Some(from), Some(to)) = (r.get(4), r.get(5)) {
                    out.days.push((from, to));
                }
            }
            ("project", _) => {
                if let Some(project) = r.get::<_, Option<String>>(1) {
                    let until = out.projects.entry(project).or_insert(end);
                    *until = until.max(end);
                }
            }
            ("held", Some(start)) => out.credit.push((start, end)),
            ("held_agent", Some(start)) => out.agent.push((start, end)),
            _ => {}
        }
    }
    out.credit = union(out.credit);
    out.agent = union(out.agent);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_outside_the_mask_is_kept() {
        let mask = [(10.0, 20.0), (30.0, 40.0)];
        assert_eq!(outside((0.0, 50.0), &mask), vec![(0.0, 10.0), (20.0, 30.0), (40.0, 50.0)]);
        assert_eq!(outside((12.0, 18.0), &mask), vec![]);
        assert_eq!(outside((15.0, 35.0), &mask), vec![(20.0, 30.0)]);
        assert_eq!(outside((20.0, 30.0), &mask), vec![(20.0, 30.0)]);
    }
}

//! Counted time for a submission: the counted seconds of the chosen projects in the chosen local days, without what
//! another live submission of the same person to the same program already holds.

use std::collections::{BTreeMap, HashSet};

use chrono::{Days, NaiveDate};
use chrono_tz::Tz;
use parallax_core::{total_secs, union, Interval};
use tokio_postgres::GenericClient;

use super::{Cut, Stretch, Sub, HOLDS};
use crate::api::stats::carved;
use crate::credit::{day_start, local_day, MAX_SPAN};
use crate::util::Res;

pub(super) fn intervals(stretches: &[Stretch]) -> Vec<Interval> {
    union(stretches.iter().map(|s| (s.start, s.end)).collect())
}

pub(super) fn secs(stretches: &[Stretch]) -> i64 {
    total_secs(&intervals(stretches)).floor() as i64
}

/// What of `(start, end)` lies outside the sorted, disjoint `taken`.
fn outside((mut start, end): Interval, taken: &[Interval]) -> Vec<Interval> {
    let mut out = Vec::new();
    for &(s, e) in &taken[taken.partition_point(|t| t.1 <= start)..] {
        if s >= end {
            break;
        }
        if s > start {
            out.push((start, s));
        }
        start = start.max(e);
    }
    if start < end {
        out.push((start, end));
    }
    out
}

pub(super) fn without(stretches: &[Stretch], taken: &[Interval]) -> Vec<Stretch> {
    stretches
        .iter()
        .flat_map(|s| outside((s.start, s.end), taken).into_iter().map(|(start, end)| Stretch { start, end, ..s.clone() }))
        .collect()
}

/// Time held by the person's other live or approved submissions to this program. Another program's hold nothing here.
pub(super) async fn taken(c: &impl GenericClient, program_id: i64, user_id: i64, except: i64) -> Res<Vec<Interval>> {
    let rows = c
        .query(
            &format!("SELECT s.stretches FROM submissions s WHERE s.user_id = $1 AND s.id <> $2 AND s.program_id = $3 AND {HOLDS}"),
            &[&user_id, &except, &program_id],
        )
        .await?;
    let mut all = Vec::new();
    for r in rows {
        let stretches: Vec<Stretch> = serde_json::from_value(r.get(0))?;
        all.extend(stretches.iter().map(|s| (s.start, s.end)));
    }
    Ok(union(all))
}

/// What of the frozen figure still counts, to set beside it: without time other submissions hold, except what an
/// approval of this one let go of, unless an appeal asks for it back.
pub(super) async fn counted_now(c: &impl GenericClient, sub: &Sub, counted: &[Stretch]) -> Res<i64> {
    let mut others = taken(c, sub.program_id, sub.user_id, sub.id).await?;
    if sub.appeal.is_none() {
        let rows = c
            .query("SELECT cuts FROM submission_decisions WHERE submission_id = $1 AND state = 'final' AND outcome = 'approved'", &[&sub.id])
            .await?;
        let mut let_go = Vec::new();
        for r in rows {
            let cuts: Vec<Cut> = serde_json::from_value(r.get(0))?;
            let_go.extend(cuts.iter().filter(|c| c.reason == "other_work").map(|c| (c.start_ms as f64 / 1000.0, c.end_ms as f64 / 1000.0)));
        }
        let let_go = union(let_go);
        others = others.into_iter().flat_map(|held| outside(held, &let_go)).collect();
    }
    Ok(secs(&without(counted, &others)))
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

pub(super) async fn agent_secs(c: &impl GenericClient, user_id: i64, projects: &[String], (start, end): Interval) -> Res<i64> {
    let rows = c
        .query(
            "SELECT s.start_ts, s.end_ts FROM agent_spans s
             LEFT JOIN project_aliases a ON a.user_id = s.user_id AND a.alias = s.project
             WHERE s.user_id = $1 AND s.start_ts >= $2 AND s.start_ts < $3 AND s.end_ts > $4
               AND COALESCE(a.canonical, s.project) = ANY($5)",
            &[&user_id, &(start - MAX_SPAN), &end, &start, &projects],
        )
        .await?;
    let runs = rows.iter().map(|r| (r.get::<_, f64>(0).max(start), r.get::<_, f64>(1).min(end))).filter(|r| r.1 > r.0).collect();
    Ok(total_secs(&union(runs)).floor() as i64)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_taken_is_left_out() {
        let taken = [(10.0, 20.0), (30.0, 40.0)];
        assert_eq!(outside((0.0, 50.0), &taken), [(0.0, 10.0), (20.0, 30.0), (40.0, 50.0)]);
        assert_eq!(outside((12.0, 18.0), &taken), []);
        assert_eq!(outside((15.0, 35.0), &taken), [(20.0, 30.0)]);
        assert_eq!(outside((40.0, 41.0), &taken), [(40.0, 41.0)]);
    }
}

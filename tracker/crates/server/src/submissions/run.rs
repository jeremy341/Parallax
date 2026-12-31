//! The signals and checks on a person's record. They inform a program that asks; nothing is kept and nothing counted
//! changes.

use std::collections::{HashMap, HashSet};

use chrono_tz::Tz;
use parallax_core::{total_secs, Interval};

use super::checks::{self, Found, Item};
use super::{time, Names, Stretch};
use crate::api::stats::{load_pieces, Span};
use crate::credit::local_day;
use crate::signals;
use crate::util::{human, Res};
use crate::{proof, St};

const PROMPTS_READ: i64 = 20_000;
const COMMITS_READ: i64 = 500;
const TWINS_READ: i64 = 2000;

/// Proof requests about some stretches, begun before `$2`. `$1` the person, `$3` and `$4` the starts and ends.
const OVERLAPS: &str = "r.user_id = $1 AND r.start_ts < $2
    AND EXISTS (SELECT 1 FROM unnest($3::float8[], $4::float8[]) AS t(a, b) WHERE r.start_ts < t.b AND r.end_ts > t.a)";

const SIGNALS: &[&str] = &["long_day", "unbroken_input", "regular_input", "dense_input", "missing_input", "overlap", "no_output",
                           "commit_dates", "blind_device", "late_upload"];
const FROM_INPUT: &[&str] = &["unbroken_input", "regular_input", "dense_input", "missing_input"];

/// `canon_commits!` of the recorded ids in `$2` only.
macro_rules! visible_commits {
    () => {
        "(SELECT DISTINCT ON (COALESCE(a.canonical, c.project), c.sha) COALESCE(a.canonical, c.project) AS project,
                 c.sha, c.ts, c.files, c.added, c.removed, c.via
          FROM commits c LEFT JOIN project_aliases a ON a.user_id = c.user_id AND a.alias = c.project
          WHERE c.user_id = $1 AND c.project = ANY($2)
          ORDER BY COALESCE(a.canonical, c.project), c.sha, (c.via IS NOT DISTINCT FROM 'arrived'), c.ts)"
    };
}

/// What the checks on a person's own record look at.
#[derive(Clone, Copy)]
pub(super) struct Record<'a> {
    pub user_id: i64,
    pub tz: Tz,
    pub range: Interval,
    /// The counted stretches in question.
    pub stretches: &'a [Stretch],
    /// The names the projects are shown under.
    pub shown: &'a [String],
    pub names: &'a Names,
    /// Every computer of the person, with what evidence may call it.
    pub devices: &'a HashMap<i64, String>,
}

/// The checks that need only the record, and the input seen in the stretches.
pub(super) async fn record_checks(st: &St, r: &Record<'_>) -> Res<(Found, f64)> {
    let Record { user_id, tz, stretches, names, devices, .. } = *r;
    let projects = names.canonical.clone();
    let (start, end) = r.range;
    let ids: Vec<i64> = devices.keys().copied().collect();
    let (mut pieces, mut facts) =
        tokio::try_join!(load_pieces(st, user_id, start, end), signals::load(st, user_id, &ids, (start, end)))?;
    let chosen = |p: &str| projects.iter().any(|c| c == p);
    pieces.retain(|p| p.span.project.as_deref().is_some_and(chosen));
    for p in &mut pieces {
        p.span.project = p.span.project.as_deref().map(|id| names.show(id));
    }
    let spans_of: Vec<&Span> = pieces.iter().map(|p| &p.span).collect();
    let held = time::intervals(stretches);

    let c = st.pool.get().await?;
    let mine: Vec<(String, String, f64, i64)> = c
        .query(
            concat!("SELECT sha, project, ts, added::bigint FROM ", visible_commits!(),
                    " c WHERE ts >= $3 AND ts < $4 AND via IS DISTINCT FROM 'arrived' ORDER BY ts LIMIT $5"),
            &[&user_id, &names.recorded, &start, &end, &COMMITS_READ],
        )
        .await?
        .iter()
        .map(|r| (r.get(0), names.show(r.get(1)), r.get(2), r.get(3)))
        .collect();
    let counts = c
        .query(
            concat!("SELECT project, count(*) FROM ", visible_commits!(), " c WHERE ts >= $3 AND ts < $4 GROUP BY project"),
            &[&user_id, &names.recorded, &start, &end],
        )
        .await?;
    facts.commits = counts.iter().map(|r| (names.show(r.get(0)), r.get(1))).collect();
    facts.saves = std::mem::take(&mut facts.saves).into_iter().filter(|(p, _)| chosen(p)).map(|(p, n)| (names.show(&p), n)).collect();
    // A commit kept under a hidden project is not named either.
    let hidden: HashSet<String> = c
        .query(
            "SELECT sha FROM commits WHERE user_id = $1 AND sha = ANY($2)
             GROUP BY sha HAVING NOT bool_or(project = ANY($3))",
            &[&user_id, &facts.dated.iter().map(|d| d.sha.clone()).collect::<Vec<_>>(), &names.recorded],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    facts.dated.retain(|d| chosen(&d.project) && !hidden.contains(&d.sha));
    for d in &mut facts.dated {
        d.project = names.show(&d.project);
    }

    let mut found = Found::default();
    let signals =
        signals::detect(&signals::Inputs { tz, devices, spans: &spans_of, facts: &facts, within: Some(&held) });
    for &id in SIGNALS {
        if !signals.iter().any(|s| s.id == id) && !(facts.input_truncated && FROM_INPUT.contains(&id)) {
            found.clear.push(id.to_string());
        }
    }
    for s in signals {
        let evidence = s
            .evidence
            .into_iter()
            .map(|e| Item { day: e.day.map(|d| d.to_string()), start_ms: e.start_ms, end_ms: e.end_ms, ..Item::new(e.text) })
            .collect();
        found.push(checks::Check {
            id: s.id.into(),
            level: s.level.as_str().into(),
            title: s.title.into(),
            explanation: s.explanation.into(),
            honest: checks::honest(s.id).into(),
            evidence,
            more: s.more,
        });
    }
    let input: f64 = held.iter().filter_map(|&iv| signals::input_seen(&facts, iv)).sum();

    let prompts: Vec<(f64, i64)> = c
        .query(
            "SELECT DISTINCT e.ts, CASE WHEN e.body->>'words' ~ '^[0-9]{1,9}$' THEN (e.body->>'words')::bigint ELSE 0 END
             FROM events e LEFT JOIN project_aliases a ON a.user_id = $2 AND a.alias = e.project
             WHERE e.device_id = ANY($1) AND e.kind = 'prompt' AND e.ts >= $3 AND e.ts < $4
               AND COALESCE(a.canonical, e.project) = ANY($5)
             ORDER BY 1 LIMIT $6",
            &[&ids, &user_id, &start, &end, &projects, &PROMPTS_READ],
        )
        .await?
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    found.ran("regular_prompts", checks::regular_prompts(tz, &prompts));
    found.ran("no_long_break", checks::no_long_break(tz, &held));

    let per_project: Vec<(String, f64, i64)> = r
        .shown
        .iter()
        .map(|p| {
            let own = stretches.iter().filter(|s| &s.project == p).map(|s| (s.start, s.end)).collect();
            let outputs = facts.commits.get(p).copied().unwrap_or(0) + facts.saves.get(p).copied().unwrap_or(0);
            (p.clone(), total_secs(&parallax_core::union(own)), outputs)
        })
        .collect();
    found.ran("little_output", checks::little_output(&per_project));

    found.ran("large_commit", checks::large_commit(tz, &mine));

    let twins = c
        .query(
            "WITH mine AS (
                 SELECT s.start_ts, s.end_ts FROM spans s
                 LEFT JOIN project_aliases a ON a.user_id = s.user_id AND a.alias = s.project
                 WHERE s.user_id = $1 AND s.start_ts >= $2 AND s.start_ts < $3 AND s.end_ts - s.start_ts >= 30
                   AND COALESCE(a.canonical, s.project) = ANY($4)
                 ORDER BY s.start_ts LIMIT $5)
             , pairs AS (SELECT DISTINCT o.user_id, m.start_ts, m.end_ts FROM mine m
                   JOIN spans o ON o.start_ts = m.start_ts AND o.end_ts = m.end_ts AND o.end_ts - o.start_ts >= 30 AND o.user_id <> $1),
             most AS (SELECT user_id, count(*) AS n FROM pairs GROUP BY user_id HAVING count(*) >= 10 ORDER BY 2 DESC LIMIT 5)
             SELECT p.start_ts, p.end_ts, most.n FROM pairs p JOIN most USING (user_id) ORDER BY most.n DESC, p.user_id, p.start_ts",
            &[&user_id, &start, &end, &projects, &TWINS_READ],
        )
        .await?;
    found.ran(
        "copied_record",
        twins
            .iter()
            .map(|r| {
                let n: i64 = r.get(2);
                Item::new(format!("One of {n} stretches that start and end at the same millisecond as in another account"))
                    .over(tz, (r.get(0), r.get(1)))
            })
            .collect(),
    );

    let shas: Vec<String> = mine.iter().map(|m| m.0.clone()).collect();
    let shared = c
        .query(
            "SELECT o.user_id, array_agg(DISTINCT left(o.sha, 7)), count(DISTINCT o.sha)
             FROM commits o JOIN commits m ON m.user_id = $1 AND m.sha = o.sha AND m.added = o.added AND m.removed = o.removed
             WHERE o.sha = ANY($2) AND o.user_id <> $1 AND o.via IS DISTINCT FROM 'arrived'
             GROUP BY o.user_id ORDER BY 3 DESC LIMIT 5",
            &[&user_id, &shas],
        )
        .await?;
    found.ran(
        "shared_commits",
        shared
            .iter()
            .map(|r| {
                let short: Vec<String> = r.get(1);
                let n: i64 = r.get(2);
                let what = checks::plural(n, "commit is also in another account", "commits are also in another account");
                Item::new(format!("{what}: {}", short.iter().take(8).cloned().collect::<Vec<_>>().join(", ")))
            })
            .collect(),
    );

    Ok((found, input))
}

/// Picture requests about these stretches that ran out.
pub(super) async fn proof_checks(c: &tokio_postgres::Client, user_id: i64, tz: Tz, stretches: &[Stretch], end: f64, found: &mut Found) -> Res<()> {
    let (starts, ends): (Vec<f64>, Vec<f64>) = stretches.iter().map(|s| (s.start, s.end)).unzip();
    let requests = c
        .query(
            &format!(
                "SELECT r.start_ts, r.end_ts, r.due_ts, r.sent_at IS NOT NULL, r.purged_at IS NOT NULL
                 FROM proof_requests r WHERE {OVERLAPS} ORDER BY r.start_ts"
            ),
            &[&user_id, &end, &starts, &ends],
        )
        .await?;
    if !requests.is_empty() {
        let now = crate::util::now();
        let missed = requests
            .iter()
            .filter(|r| proof::status(r.get(3), None, r.get(4), r.get(2), now) == "missed")
            .map(|r| {
                let span: Interval = (r.get(0), r.get(1));
                Item::new(format!("Pictures for {} on {}", human(span.1 - span.0), local_day(tz, span.0).format("%b %-d"))).over(tz, span)
            })
            .collect();
        found.ran("proof_missed", missed);
    }
    Ok(())
}

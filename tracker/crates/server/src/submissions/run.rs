//! Gathers what the checks look at and keeps their results, and asks GitHub from the background tick. Neither is done
//! while a connection is held for something else.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use chrono::DateTime;
use chrono_tz::Tz;
use futures_util::StreamExt;
use parallax_core::{total_secs, Interval};
use serde_json::{json, Map, Value};

use super::checks::{self, Found, Item, RepoFacts};
use super::{repo_key, repo_link, time, visible_commits, Names, RepoLink, Stretch, Sub, CONNECTED, LIVE, OVERLAPS};
use crate::aliases;
use crate::api::stats::{load_pieces, Span};
use crate::credit::local_day;
use crate::signals;
use crate::util::{human, Res};
use crate::{github, proof, St};

const PROMPTS_READ: i64 = 20_000;
const COMMITS_READ: i64 = 500;
/// Long stretches of this account looked up in other accounts, at most.
const TWINS_READ: i64 = 2000;
const SHAS_KNOWN: i64 = 20_000;
const REPOS: usize = 5;
const REPO_TIMEOUT: Duration = Duration::from_secs(40);
const TRIES: i32 = 3;
const PER_TICK: i64 = 5;
/// Submissions asked about side by side.
const AT_ONCE: usize = 3;

const SIGNALS: &[&str] = &["long_day", "unbroken_input", "regular_input", "dense_input", "missing_input", "overlap", "no_output",
                           "commit_dates", "blind_device", "late_upload"];
const FROM_INPUT: &[&str] = &["unbroken_input", "regular_input", "dense_input", "missing_input"];

/// Runs the signals and checks for one submission and keeps the results with it.
pub async fn run(st: &St, id: i64) -> Res<()> {
    let (sub, names, every, devices) = {
        let c = st.pool.get().await?;
        let Some(sub) = Sub::load(&**c, id).await? else { return Ok(()) };
        let map = aliases::map(&c, sub.user_id).await?;
        // Closed evidence is not looked at again.
        if !sub.connected {
            return Ok(());
        }
        let (sub, names) = sub.merged(&c).await?;
        // Every id the chosen projects have had, to find earlier submissions that stored an older one.
        let mut every = names.canonical.clone();
        every.extend(map.iter().filter(|m| names.canonical.contains(m.1)).map(|m| m.0.clone()));
        let devices: HashMap<i64, String> = c
            .query("SELECT id, name FROM devices WHERE user_id = $1", &[&sub.user_id])
            .await?
            .iter()
            .map(|r| (r.get(0), r.get(1)))
            .collect();
        (sub, names, every, devices)
    };
    // Nothing later than the moment of sending is looked at.
    let (start, end) = sub.until_sent();
    let projects = names.canonical.clone();
    let tz = sub.tz;
    let record = Record {
        user_id: sub.user_id,
        tz,
        range: (start, end),
        stretches: &sub.stretches,
        shown: &sub.projects,
        names: &names,
        devices: &devices,
    };
    let (mut found, input) = record_checks(st, &record).await?;
    let c = st.pool.get().await?;

    let related = c
        .query(
            "SELECT s.user_id = $2, s.status, extract(epoch FROM s.submitted_at)::float8, s.repo_key = $1, s.id < $3
             FROM submissions s
             WHERE s.program_id = $5 AND s.id <> $3 AND s.status <> 'withdrawn'
               AND (s.repo_key = $1 OR (s.user_id = $2 AND s.projects && $4))
             ORDER BY s.id LIMIT 100",
            &[&sub.repo_key, &sub.user_id, &sub.id, &every, &sub.program_id],
        )
        .await?;
    let (mut elsewhere, mut again, mut declined) = (Vec::new(), Vec::new(), Vec::new());
    for r in &related {
        let (own, status, at, same_repo, earlier): (bool, String, f64, bool, bool) = (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4));
        let date = DateTime::from_timestamp(at as i64, 0).map_or_else(String::new, |d| d.with_timezone(&tz).format("%b %-d, %Y").to_string());
        let item = |text: String| Item::new(text).on(tz, at);
        if !own {
            elsewhere.push(item(format!("Submitted by another account on {date}")));
        } else if earlier {
            if same_repo {
                again.push(item(format!("Submitted on {date}")));
            }
            if status == "rejected" {
                declined.push(item(format!("A submission sent on {date} was not accepted")));
            }
        }
    }
    found.ran("repo_elsewhere", elsewhere);
    found.ran("repo_again", again);
    found.ran("earlier_decision", declined);

    proof_checks(&c, sub.user_id, sub.program_id, tz, &sub.stretches, end, &mut found).await?;

    let now_counted = time::counted(&**c, sub.user_id, &projects, sub.until_sent()).await?;
    let now_counted = time::secs(&time::without(&now_counted, &time::taken(&**c, sub.program_id, sub.user_id, sub.id).await?));
    let changed = ((now_counted - sub.counted).abs() > 60).then(|| {
        Item::new(format!("{} when sent, {} now", human(sub.counted as f64), human(now_counted as f64)))
    });
    found.ran("time_changed", changed.into_iter().collect());

    // What GitHub last answered stands while it is asked again.
    let repos: Vec<RepoFacts> = serde_json::from_value(sub.github["repos"].clone()).unwrap_or_default();
    if !repos.iter().all(passing) {
        checks::github(&mut found, &repos, sub.stretches.first().map(|s| s.start));
    }

    found.clear.retain(|id| !sub.checks_off.contains(id));
    found.checks.retain(|c| !sub.checks_off.contains(&c.id));
    let found = found.sorted();
    let stored = serde_json::to_value(&found.checks)?;
    c.execute(
        &format!(
            "UPDATE submissions s SET checks = $3, clear = $4, checked_at = now(), input_secs = $5, version = version + 1
             WHERE s.id = $1 AND s.round = $2 AND {LIVE}"
        ),
        &[&sub.id, &sub.round, &stored, &json!(found.clear), &(input.floor() as i64)],
    )
    .await?;
    Ok(())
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

/// Picture requests about these stretches that ran out, or that a reviewer of this program found not to match.
pub(super) async fn proof_checks(
    c: &tokio_postgres::Client,
    user_id: i64,
    program_id: i64,
    tz: Tz,
    stretches: &[Stretch],
    end: f64,
    found: &mut Found,
) -> Res<()> {
    let (starts, ends): (Vec<f64>, Vec<f64>) = stretches.iter().map(|s| (s.start, s.end)).unzip();
    let requests = c
        .query(
            &format!(
                "SELECT r.start_ts, r.end_ts, r.due_ts, r.sent_at IS NOT NULL, a.decision, r.purged_at IS NOT NULL
                 FROM proof_requests r LEFT JOIN proof_answers a ON a.request_id = r.id AND a.program_id = $5
                 WHERE {OVERLAPS} ORDER BY r.start_ts"
            ),
            &[&user_id, &end, &starts, &ends, &program_id],
        )
        .await?;
    if !requests.is_empty() {
        let now = crate::util::now();
        let (mut missed, mut not_ok) = (Vec::new(), Vec::new());
        for r in &requests {
            let span: Interval = (r.get(0), r.get(1));
            let item = || Item::new(format!("Pictures for {} on {}", human(span.1 - span.0), local_day(tz, span.0).format("%b %-d"))).over(tz, span);
            match proof::status(r.get(3), r.get(4), r.get(5), r.get(2), now) {
                "missed" => missed.push(item()),
                "not_ok" => not_ok.push(item()),
                _ => {}
            }
        }
        found.ran("proof_missed", missed);
        found.ran("proof_not_ok", not_ok);
    }
    Ok(())
}

/// The repositories to ask about: those of the chosen projects, and the one in the form. Each commit goes with its
/// project's repository, or with the form's where the project has none.
async fn ask(st: &St, token: &str, id: i64) -> Res<(Vec<RepoFacts>, Map<String, Value>)> {
    let (sub, urls, commits, known) = {
        let c = st.pool.get().await?;
        let Some(sub) = Sub::load(&**c, id).await?.filter(|s| s.connected) else { return Ok(Default::default()) };
        let (sub, names) = sub.merged(&c).await?;
        let urls: HashMap<String, String> = c
            .query(
                "SELECT id, repo_url FROM projects WHERE user_id = $1 AND id = ANY($2) AND repo_url IS NOT NULL",
                &[&sub.user_id, &sub.projects],
            )
            .await?
            .iter()
            .map(|r| (r.get(0), r.get(1)))
            .collect();
        let commits: Vec<(String, String, i32, i32)> = c
            .query(
                concat!("SELECT project, sha, added, removed FROM ", visible_commits!(),
                        " c WHERE ts >= $3 AND ts < $4 ORDER BY ts DESC, sha LIMIT $5"),
                &[&sub.user_id, &names.recorded, &sub.start, &sub.until_sent().1, &COMMITS_READ],
            )
            .await?
            .iter()
            .map(|r| (names.show(r.get(0)), r.get(1), r.get(2), r.get(3)))
            .collect();
        let known: Vec<String> = c
            .query(
                "SELECT sha FROM commits WHERE user_id = $1 AND via IS DISTINCT FROM 'arrived' ORDER BY ts DESC LIMIT $2",
                &[&sub.user_id, &SHAS_KNOWN],
            )
            .await?
            .iter()
            .map(|r| r.get(0))
            .collect();
        (sub, urls, commits, known)
    };
    let mut facts = Vec::new();
    let unread = |error: &str| RepoFacts { url: sub.repo_url.clone(), error: Some(error.into()), ..Default::default() };
    let form = match repo_link(&sub.repo_url) {
        RepoLink::Repo(repo) => Some(repo),
        RepoLink::NotARepo => {
            facts.push(unread(checks::NOT_A_REPO));
            None
        }
        RepoLink::Elsewhere => {
            facts.push(unread(checks::ELSEWHERE));
            None
        }
    };
    let mut repos: Vec<github::Repo> = form.iter().cloned().collect();
    let mut seen: HashSet<String> = repos.iter().map(|r| repo_key(&r.url())).collect();
    for url in sub.projects.iter().filter_map(|p| urls.get(p)) {
        if let Some(repo) = github::parse_repo(url) {
            if repos.len() < REPOS && seen.insert(repo_key(&repo.url())) {
                repos.push(repo);
            }
        }
    }
    let api = github::Api { http: &st.http, url: &st.config.github_api, token };
    let window = github::Window::new(sub.start, sub.until_sent().1);
    let mut states = Map::new();
    for repo in repos {
        let key = repo_key(&repo.url());
        let mine: Vec<(String, String, i32, i32)> = commits
            .iter()
            .filter(|(project, ..)| {
                let own = urls.get(project).and_then(|u| github::parse_repo(u)).or_else(|| form.clone());
                own.is_some_and(|r| repo_key(&r.url()) == key)
            })
            .cloned()
            .collect();
        let mut shas: Vec<String> = mine.iter().map(|m| m.1.clone()).collect();
        shas.sort();
        shas.dedup();
        let mut out = RepoFacts { url: repo.url(), ..Default::default() };
        let fetched = match tokio::time::timeout(REPO_TIMEOUT, github::fetch(&api, &repo, &shas, &window)).await {
            Ok(Ok(f)) => f,
            Ok(Err(e)) => {
                facts.push(RepoFacts { error: Some(e), ..out });
                continue;
            }
            Err(_) => {
                facts.push(RepoFacts { error: Some("GitHub timed out".into()), ..out });
                continue;
            }
        };
        let by_sha: HashMap<&str, Option<&github::Commit>> =
            shas.iter().map(String::as_str).zip(fetched.found.iter().map(Option::as_ref)).collect();
        for (project, sha, added, removed) in &mine {
            let state = match github::verdict((*added).into(), (*removed).into(), by_sha.get(sha.as_str()).copied().flatten()) {
                github::Verdict::Match => {
                    out.matched += 1;
                    "match"
                }
                github::Verdict::Differ { .. } => {
                    out.differ += 1;
                    "differ"
                }
                github::Verdict::Missing => {
                    out.missing += 1;
                    "missing"
                }
            };
            states.insert(format!("{project} {sha}"), json!(state));
        }
        out.unseen = github::unseen(&fetched.history, &known).len();
        out.history = fetched.history.len();
        out.fork = fetched.about.fork;
        out.fork_of = fetched.about.fork_of;
        out.created_ms = fetched.about.created.map(|s| s * 1000);
        out.readme = Some(fetched.about.readme);
        facts.push(out);
    }
    Ok((facts, states))
}

/// A failure that asking again may get past.
fn passing(repo: &RepoFacts) -> bool {
    repo.error.as_deref().is_some_and(|e| ![github::UNREADABLE, checks::NOT_A_REPO, checks::ELSEWHERE].contains(&e))
}

async fn github_one(st: &St, token: &str, id: i64, round: i32, tries: i32) -> Res<()> {
    let (repos, commits) = ask(st, token, id).await?;
    if repos.iter().any(passing) && tries < TRIES {
        return Ok(());
    }
    let state = if !repos.is_empty() && repos.iter().all(passing) { "failed" } else { "done" };
    let stored = json!({ "repos": repos, "commits": commits });
    st.pool
        .get()
        .await?
        .execute(
            "UPDATE submissions SET github = CASE WHEN $4 = 'failed' AND github <> '{}' THEN github ELSE $3 END, github_state = $4,
                 version = version + 1 WHERE id = $1 AND round = $2",
            &[&id, &round, &stored, &state],
        )
        .await?;
    run(st, id).await
}

/// Run by the server every few minutes: checks that did not finish when a submission was sent.
pub async fn tick(st: &St) -> anyhow::Result<()> {
    let unchecked: Vec<i64> = st
        .pool
        .get()
        .await?
        .query(
            &format!(
                "SELECT s.id FROM submissions s WHERE s.checked_at IS NULL AND s.status IN ('waiting', 'second_look', 'ban_proposed') AND {CONNECTED}
                 ORDER BY s.id LIMIT 20"
            ),
            &[],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    for id in unchecked {
        if let Err(e) = run(st, id).await {
            tracing::warn!(id, error = %e.body, "submission checks failed");
        }
    }
    Ok(())
}

/// Run by the server on its own, often: the GitHub questions that are due, a few submissions side by side.
pub async fn github_tick(st: &St) -> anyhow::Result<()> {
    let Some(token) = st.config.github_token.as_deref() else {
        st.pool.get().await?.execute("UPDATE submissions SET github_state = 'off' WHERE github_state = 'waiting'", &[]).await?;
        return Ok(());
    };
    // Taking a row moves its next try on, so a failure or another server never asks twice at once.
    let due = st
        .pool
        .get()
        .await?
        .query(
            &format!(
                "UPDATE submissions SET github_tries = github_tries + 1, github_next = now() + make_interval(mins => 10 * (github_tries + 1))
                 WHERE id IN (SELECT s.id FROM submissions s WHERE s.github_state = 'waiting' AND s.github_next <= now()
                              AND s.status <> 'withdrawn' AND {CONNECTED} ORDER BY s.github_next LIMIT $1 FOR UPDATE SKIP LOCKED)
                 RETURNING id, round, github_tries"
            ),
            &[&PER_TICK],
        )
        .await?;
    futures_util::stream::iter(due)
        .for_each_concurrent(AT_ONCE, |r| async move {
            let id: i64 = r.get(0);
            if let Err(e) = github_one(st, token, id, r.get(1), r.get(2)).await {
                tracing::warn!(id, error = %e.body, "submission GitHub check failed");
            }
        })
        .await;
    Ok(())
}

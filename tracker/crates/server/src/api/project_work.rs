//! A project's counted time cut two ways, for its owner: before each commit, and by the branch an editor plugin
//! reported. Both are worked out from what is already stored, and neither can add up to more than the counted time.

use std::collections::BTreeMap;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use parallax_core::{total_secs, union, Interval};
use serde::Deserialize;
use serde_json::{json, Value};

use super::app::{date_range, reply, signed};
use crate::agent_work::FIRST_WINDOW;
use crate::aliases::{self, canon_commits, canon_projects};
use crate::api::stats::{load_carved, overlap, HEARTBEAT_SPAN};
use crate::auth::{MaybeSignedIn, Session, User};
use crate::credit::{day_start, local_day};
use crate::util::{err, now, Res};
use crate::St;

const COMMITS: i64 = 50;
const BRANCHES: usize = 50;

#[derive(Deserialize)]
pub struct WorkQ {
    name: Option<String>,
    from: Option<String>,
    to: Option<String>,
}

/// The signed-in person and the project's current id, if the project is theirs.
async fn own(st: &St, s: Option<Session>, name: Option<&str>) -> Res<(User, String)> {
    let u = signed(s)?.user;
    let missing = || err(StatusCode::NOT_FOUND, "no such project");
    let name = name.filter(|n| !n.is_empty()).ok_or_else(missing)?;
    let c = st.pool.get().await?;
    let map = aliases::map(&c, u.id).await?;
    let project = aliases::canonical(&map, name).to_string();
    c.query_opt(&format!("SELECT 1 FROM {} p WHERE p.id = $2", canon_projects!()), &[&u.id, &project])
        .await?
        .ok_or_else(missing)?;
    Ok((u, project))
}

/// The project's counted time between `lo` and `hi`, as stretches in order that don't overlap.
async fn counted(st: &St, user_id: i64, project: &str, lo: f64, hi: f64) -> Res<Vec<Interval>> {
    let spans = load_carved(st, user_id, lo, hi).await?;
    Ok(union(
        spans
            .iter()
            .filter(|s| s.class != "agent" && s.end > s.start && s.project.as_deref() == Some(project))
            .map(|s| (s.start, s.end))
            .collect(),
    ))
}

async fn commits_body(st: &St, s: Option<Session>, q: WorkQ) -> Res<Value> {
    let (u, project) = own(st, s, q.name.as_deref()).await?;
    // One more than shown, to know where the oldest one's time begins. Commits that arrived by a pull are not the
    // person's own, and don't end a stretch of their work.
    let rows: Vec<(String, f64, i32, i32, i32)> = st
        .pool
        .get()
        .await?
        .query(
            &format!(
                "SELECT sha, ts, files, added, removed FROM {} c WHERE c.project = $2 AND c.via IS DISTINCT FROM 'arrived'
                 ORDER BY ts DESC, sha LIMIT $3",
                canon_commits!()
            ),
            &[&u.id, &project, &(COMMITS + 1)],
        )
        .await?
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4)))
        .collect();
    let end = now() + 60.0;
    let lo = rows.last().map_or(end, |r| r.1 - FIRST_WINDOW);
    let time = counted(st, u.id, &project, lo, end).await?;
    let commits: Vec<Value> = rows
        .iter()
        .take(COMMITS as usize)
        .enumerate()
        .map(|(i, (sha, ts, files, added, removed))| {
            // A first commit, or one after a long break, takes at most the week before it.
            let from = rows.get(i + 1).map_or(ts - FIRST_WINDOW, |before| before.1.max(ts - FIRST_WINDOW));
            json!({ "sha": sha, "at": ts, "files": files, "added": added, "removed": removed, "counted_s": overlap(&time, from, *ts) })
        })
        .collect();
    let since_last = rows.first().map(|newest| overlap(&time, newest.1, end));
    Ok(json!({ "name": project, "commits": commits, "since_last_commit_s": since_last, "more": rows.len() > COMMITS as usize }))
}

async fn branches_body(st: &St, s: Option<Session>, q: WorkQ) -> Res<Value> {
    let (u, project) = own(st, s, q.name.as_deref()).await?;
    let tz = u.tz();
    let t = now();
    let today = local_day(tz, t);
    let (from, to) = date_range(&q.from, &q.to, today)?;
    let lo = day_start(tz, from);
    let hi = (t + 60.0).min(to.succ_opt().map_or(t + 60.0, |next| day_start(tz, next)));
    let time = counted(st, u.id, &project, lo, hi).await?;
    let c = st.pool.get().await?;
    let map = aliases::map(&c, u.id).await?;
    // A report holds until the next one, whatever it was about, two minutes at most.
    let reports = c
        .query(
            "SELECT time, till, project, branch FROM (
                 SELECT time, project, branch, LEAST(lead(time) OVER (ORDER BY time, entity_hash), time + $4::float8) AS till
                 FROM heartbeats WHERE user_id = $1 AND time >= $2 AND time < $3
             ) r WHERE project IS NOT NULL AND branch <> ''",
            &[&u.id, &(lo - HEARTBEAT_SPAN), &hi, &HEARTBEAT_SPAN],
        )
        .await?;
    let mut branches: BTreeMap<&str, f64> = BTreeMap::new();
    for r in &reports {
        if aliases::canonical(&map, r.get(2)) == project {
            let secs = overlap(&time, r.get(0), r.get(1));
            if secs > 0.0 {
                *branches.entry(r.get(3)).or_default() += secs;
            }
        }
    }
    let total = total_secs(&time);
    let named: f64 = branches.values().sum();
    let mut list: Vec<(&str, f64)> = branches.into_iter().collect();
    list.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    let other: f64 = list.iter().skip(BRANCHES).map(|b| b.1).sum();
    list.truncate(BRANCHES);
    Ok(json!({
        "name": project, "from": from.to_string(), "to": to.to_string(), "today": today.to_string(), "timezone": tz.name(),
        "counted_s": total,
        "branches": list.iter().map(|(branch, secs)| json!({ "branch": branch, "counted_s": secs })).collect::<Vec<_>>(),
        "other_branches_s": other,
        "no_branch_s": (total - named).max(0.0),
    }))
}

pub async fn commits(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<WorkQ>) -> Response {
    reply(commits_body(&st, s, q).await)
}

pub async fn branches(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<WorkQ>) -> Response {
    reply(branches_body(&st, s, q).await)
}

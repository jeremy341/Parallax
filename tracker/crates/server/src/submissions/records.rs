//! What was done: the reviewer log, the numbers and the program's audit log. Each is of one program only, and a member
//! who is not a lead reads their own rows of the first two.

use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use serde_json::{json, Value};

use super::reviewer::{paging, pattern};
use super::{ms, refuse, reply, Viewer};
use crate::auth::MaybeSignedIn;
use crate::util::{err, Res};
use crate::St;

const ROWS: i64 = 50;

type Params = Query<HashMap<String, String>>;

/// A parameter that was given and not left empty.
fn given<'a>(q: &'a HashMap<String, String>, name: &str) -> Option<&'a str> {
    q.get(name).map(String::as_str).filter(|v| !v.is_empty())
}

/// Fraud reviewers have no part in deciding, so they have no log or numbers of it.
fn reviews(viewer: &Viewer) -> Res<()> {
    if viewer.role == "fraud" {
        return Err(err(StatusCode::FORBIDDEN, "Your role is fraud reviews only."));
    }
    Ok(())
}

async fn log_body(st: &St, viewer: Viewer, q: HashMap<String, String>) -> Res<Value> {
    reviews(&viewer)?;
    let own = (!viewer.can.lead).then_some(viewer.id);
    let (reviewer, outcome, search) = (given(&q, "reviewer"), given(&q, "outcome"), given(&q, "q").and_then(pattern));
    const FROM: &str = "FROM submission_decisions d JOIN submissions s ON s.id = d.submission_id
        JOIN users u ON u.id = s.user_id LEFT JOIN users r ON r.id = d.decided_by
        WHERE s.program_id = $1 AND s.user_id <> $2 AND ($3::bigint IS NULL OR d.decided_by = $3)
          AND ($4::text IS NULL OR r.username = $4) AND ($5::text IS NULL OR d.outcome = $5)
          AND ($6::text IS NULL OR s.title ILIKE $6 OR u.username ILIKE $6)";
    let c = st.pool.get().await?;
    let total: i64 = c
        .query_one(&format!("SELECT count(*) {FROM}"), &[&viewer.program, &viewer.id, &own, &reviewer, &outcome, &search])
        .await?
        .get(0);
    let (page, size) = paging(&q, total, ROWS);
    let rows: Vec<Value> = c
        .query(
            &format!(
                "SELECT d.id, s.id, s.title, u.username, COALESCE(r.username, 'deleted account'), d.outcome, d.kind, d.state,
                        d.round, s.claimed_secs, d.approved_secs, d.message, d.note, d.opened,
                        extract(epoch FROM d.decided_at)::float8
                 {FROM} ORDER BY d.decided_at DESC, d.id DESC LIMIT $7 OFFSET $8"
            ),
            &[&viewer.program, &viewer.id, &own, &reviewer, &outcome, &search, &size, &((page - 1) * size)],
        )
        .await?
        .iter()
        .map(|r| {
            json!({
                "id": r.get::<_, i64>(0), "submission_id": r.get::<_, i64>(1), "title": r.get::<_, &str>(2),
                "username": r.get::<_, &str>(3), "reviewer": r.get::<_, &str>(4), "outcome": r.get::<_, &str>(5),
                "kind": r.get::<_, &str>(6), "state": r.get::<_, &str>(7), "round": r.get::<_, i32>(8),
                "claimed_secs": r.get::<_, i64>(9), "approved_secs": r.get::<_, Option<i64>>(10), "message": r.get::<_, &str>(11),
                "note": r.get::<_, &str>(12), "opened": r.get::<_, Option<Value>>(13), "at_ms": ms(r.get(14)),
            })
        })
        .collect();
    let reviewers: Vec<Value> = c
        .query(
            "SELECT u.username, u.display_name FROM program_members m JOIN users u ON u.id = m.user_id
             WHERE m.program_id = $1 AND m.role <> 'fraud' AND ($2::bigint IS NULL OR m.user_id = $2) ORDER BY u.username",
            &[&viewer.program, &own],
        )
        .await?
        .iter()
        .map(|r| json!({ "username": r.get::<_, &str>(0), "name": r.get::<_, Option<&str>>(1) }))
        .collect();
    Ok(json!({ "total": total, "page": page, "size": size, "reviewers": reviewers, "rows": rows }))
}

pub async fn log(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(program): Path<String>, Query(q): Params) -> Response {
    reply(async { log_body(&st, Viewer::of(&st, s, &program).await?, q).await }.await)
}

/// Whether a decision `d` was made in the last `$2` days, whole UTC dates with today as one, so that totals are those of
/// the days shown. Always for 0.
const IN_DAYS: &str = "($2::int = 0 OR COALESCE(d.confirmed_at, d.decided_at)
    >= ((now() AT TIME ZONE 'UTC')::date - ($2::int - 1))::timestamp AT TIME ZONE 'UTC')";

/// Final decisions of program `$1` in the last `$2` days, all of them for 0, by reviewer `$3` when there is one. A
/// confirmed ban counts as not accepted. `latest` marks the one a submission's hours are counted by.
fn decided() -> String {
    format!(
        "WITH done AS (
    SELECT CASE WHEN d.outcome = 'ban' THEN 'rejected' ELSE d.outcome END AS outcome, d.approved_secs, s.claimed_secs,
           COALESCE(d.confirmed_at, d.decided_at) AS at, CASE WHEN d.round = s.round THEN s.submitted_at END AS sent,
           NOT EXISTS (SELECT 1 FROM submission_decisions n WHERE n.submission_id = d.submission_id AND n.state = 'final'
               AND (COALESCE(n.confirmed_at, n.decided_at), n.id) > (COALESCE(d.confirmed_at, d.decided_at), d.id)) AS latest
    FROM submission_decisions d JOIN submissions s ON s.id = d.submission_id
    WHERE s.program_id = $1 AND d.state = 'final' AND ($3::text IS NULL OR d.decided_by = (SELECT id FROM users WHERE username = $3))
      AND {IN_DAYS})"
    )
}

async fn stats_body(st: &St, viewer: Viewer, q: HashMap<String, String>) -> Res<Value> {
    reviews(&viewer)?;
    let days: i32 = match given(&q, "days") {
        None | Some("30") => 30,
        Some("7") => 7,
        Some("0") => 0,
        Some(_) => return Err(refuse("Choose 7, 30 or 0 days.")),
    };
    // The totals are the program's; only a lead narrows them to one reviewer.
    let one = given(&q, "reviewer").filter(|_| viewer.can.lead);
    let c = st.pool.get().await?;
    let done = c
        .query_one(
            &format!(
                "{} SELECT count(*) FILTER (WHERE outcome = 'approved'), count(*) FILTER (WHERE outcome = 'changes'),
                    count(*) FILTER (WHERE outcome = 'rejected'),
                    COALESCE(sum(approved_secs) FILTER (WHERE latest AND outcome = 'approved'), 0)::bigint,
                    COALESCE(sum(claimed_secs) FILTER (WHERE latest), 0)::bigint,
                    percentile_cont(0.5) WITHIN GROUP (ORDER BY extract(epoch FROM at - sent)::float8)
                 FROM done",
                decided()
            ),
            &[&viewer.program, &days, &one],
        )
        .await?;
    let waiting = c
        .query_one(
            "SELECT count(*), extract(epoch FROM min(submitted_at))::float8 FROM submissions
             WHERE program_id = $1 AND status = 'waiting'",
            &[&viewer.program],
        )
        .await?;
    let by_day: Vec<Value> = c
        .query(
            &format!(
                "{} SELECT to_char(at AT TIME ZONE 'UTC', 'YYYY-MM-DD'), count(*) FILTER (WHERE outcome = 'approved'),
                    count(*) FILTER (WHERE outcome = 'changes'), count(*) FILTER (WHERE outcome = 'rejected')
                 FROM done GROUP BY 1 ORDER BY 1",
                decided()
            ),
            &[&viewer.program, &days, &one],
        )
        .await?
        .iter()
        .map(|r| {
            json!({ "day": r.get::<_, &str>(0), "approved": r.get::<_, i64>(1), "changes": r.get::<_, i64>(2),
                    "rejected": r.get::<_, i64>(3) })
        })
        .collect();
    let own = (!viewer.can.lead).then_some(viewer.id);
    let reviewers: Vec<Value> = c
        .query(
            &format!("SELECT u.username, u.display_name,
                    count(*) FILTER (WHERE d.decided_by = m.user_id AND d.state = 'final' AND d.outcome = 'approved'),
                    count(*) FILTER (WHERE d.decided_by = m.user_id AND d.state = 'final' AND d.outcome = 'changes'),
                    count(*) FILTER (WHERE d.decided_by = m.user_id AND d.state = 'final' AND d.outcome IN ('rejected', 'ban')),
                    count(*) FILTER (WHERE d.confirmed_by = m.user_id AND d.state = 'final'),
                    count(*) FILTER (WHERE d.confirmed_by = m.user_id AND d.state IN ('returned', 'dropped')),
                    percentile_cont(0.5) WITHIN GROUP (ORDER BY (d.opened->>'secs')::float8)
                        FILTER (WHERE d.decided_by = m.user_id),
                    extract(epoch FROM max(CASE WHEN d.confirmed_by = m.user_id THEN d.confirmed_at ELSE d.decided_at END))::float8
             FROM program_members m JOIN users u ON u.id = m.user_id
             LEFT JOIN (submission_decisions d JOIN submissions s ON s.id = d.submission_id)
               ON s.program_id = m.program_id AND (d.decided_by = m.user_id OR d.confirmed_by = m.user_id)
               AND {IN_DAYS}
             WHERE m.program_id = $1 AND m.role <> 'fraud' AND ($3::text IS NULL OR u.username = $3)
               AND ($4::bigint IS NULL OR m.user_id = $4)
             GROUP BY m.user_id, u.id ORDER BY u.username"),
            &[&viewer.program, &days, &one, &own],
        )
        .await?
        .iter()
        .map(|r| {
            json!({ "username": r.get::<_, &str>(0), "name": r.get::<_, Option<&str>>(1), "approved": r.get::<_, i64>(2),
                    "changes": r.get::<_, i64>(3), "rejected": r.get::<_, i64>(4), "confirmed": r.get::<_, i64>(5),
                    "sent_back": r.get::<_, i64>(6), "median_secs": r.get::<_, Option<f64>>(7).map(|s| s.round() as i64),
                    "last_ms": r.get::<_, Option<f64>>(8).map(ms) })
        })
        .collect();
    Ok(json!({
        "days": days,
        "totals": {
            "approved": done.get::<_, i64>(0), "changes": done.get::<_, i64>(1), "rejected": done.get::<_, i64>(2),
            "waiting": waiting.get::<_, i64>(0), "approved_secs": done.get::<_, i64>(3), "claimed_secs": done.get::<_, i64>(4),
            "median_wait_secs": done.get::<_, Option<f64>>(5).map(|s| s.round() as i64),
            "oldest_ms": waiting.get::<_, Option<f64>>(1).map(ms),
        },
        "by_day": by_day, "reviewers": reviewers,
    }))
}

pub async fn stats(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(program): Path<String>, Query(q): Params) -> Response {
    reply(async { stats_body(&st, Viewer::of(&st, s, &program).await?, q).await }.await)
}

async fn audit_body(st: &St, viewer: Viewer, q: HashMap<String, String>) -> Res<Value> {
    if !viewer.can.lead {
        return Err(err(StatusCode::FORBIDDEN, "Only a lead can do that."));
    }
    let c = st.pool.get().await?;
    // Who acted on their own submission is not for a lead to read either.
    const OTHERS: &str = "e.program_id = $1 AND e.subject_id IS DISTINCT FROM $2";
    let total: i64 = c
        .query_one(&format!("SELECT count(*) FROM program_events e WHERE {OTHERS}"), &[&viewer.program, &viewer.id])
        .await?
        .get(0);
    let (page, size) = paging(&q, total, ROWS);
    let rows: Vec<Value> = c
        .query(
            &format!(
                "SELECT extract(epoch FROM e.at)::float8, u.username, e.text, e.detail FROM program_events e
                 LEFT JOIN users u ON u.id = e.actor_id WHERE {OTHERS} ORDER BY e.id DESC LIMIT $3 OFFSET $4"
            ),
            &[&viewer.program, &viewer.id, &size, &((page - 1) * size)],
        )
        .await?
        .iter()
        .map(|r| {
            json!({ "at_ms": ms(r.get(0)), "by": r.get::<_, Option<&str>>(1), "text": r.get::<_, &str>(2),
                    "detail": r.get::<_, Option<&str>>(3) })
        })
        .collect();
    Ok(json!({ "total": total, "page": page, "size": size, "rows": rows }))
}

pub async fn audit(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(program): Path<String>, Query(q): Params) -> Response {
    reply(async { audit_body(&st, Viewer::of(&st, s, &program).await?, q).await }.await)
}

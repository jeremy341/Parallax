//! Deleting a day, a range of days or a whole project from one's own history. `preview` says what would go, `delete` does
//! it, and there is no way back. Everything made from the deleted time goes with it, and `history.rs` keeps it from coming
//! back. What was only trimmed is never worked out again, so no figure can go up.
//!
//! Records already given to programs (claims and the old desk's submissions) stay as they were: a program that read one
//! has it, and they are not changed or deleted here. Reviewers' decisions on picture requests stay, without the pictures.

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::NaiveDate;
use parallax_core::{union, Interval};
use serde::Deserialize;
use serde_json::{json, Value};
use deadpool_postgres::Transaction;

use super::app::{reply, signed};
use super::stats::carved;
use crate::aliases;
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::{carve, day_start, local_day, lock_user, Piece};
use crate::history::outside;
use crate::limits::{self, Bucket};
use crate::util::{err, now, Res};
use crate::{audit, live, proof, St};

/// What the request for a deletion of days has to say back. A project's is its name.
const CONFIRM_DAYS: &str = "delete";
/// How far past what was deleted, into time nothing was counted in, credit worked out again is kept away.
const BESIDE: f64 = 3600.0;
const FOREVER: f64 = 1e11;

pub fn routes() -> Router<St> {
    Router::new()
        .route("/api/app/history/preview", get(preview))
        .route("/api/app/history/delete", post(delete))
}

#[derive(Deserialize, Default)]
struct Asked {
    from: Option<String>,
    to: Option<String>,
    project: Option<String>,
}

enum Target {
    Days { from: NaiveDate, to: NaiveDate, start: f64, end: f64 },
    /// The project's current id and every id merged into it.
    Project { name: String, ids: Vec<String> },
}

async fn target(tx: &Transaction<'_>, user_id: i64, tz: chrono_tz::Tz, asked: &Asked, at: f64) -> Res<Target> {
    let bad = |m: &str| err(StatusCode::BAD_REQUEST, m);
    let given = |s: &Option<String>| s.clone().filter(|s| !s.is_empty());
    match (given(&asked.from), given(&asked.to), given(&asked.project)) {
        (Some(from), Some(to), None) => {
            let date = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| bad("Give dates as YYYY-MM-DD."));
            let (from, to) = (date(&from)?, date(&to)?);
            if from > to {
                return Err(bad("The first day is after the last."));
            }
            if from < NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid epoch") || to > local_day(tz, at) {
                return Err(bad("Choose days from 1970 up to today."));
            }
            // Today's is what there is so far: work done later counts again.
            let end = to.succ_opt().map_or(at, |next| day_start(tz, next).min(at));
            Ok(Target::Days { from, to, start: day_start(tz, from), end })
        }
        (None, None, Some(name)) => {
            let map = aliases::map(tx, user_id).await?;
            if let Some(into) = map.get(&name) {
                return Err(bad(&format!("This project is merged into {into}. Delete that one, or unmerge this first.")));
            }
            let mut ids: Vec<String> = map.iter().filter(|(_, canonical)| **canonical == name).map(|(alias, _)| alias.clone()).collect();
            ids.push(name.clone());
            let known: bool = tx
                .query_one(
                    "SELECT EXISTS (SELECT 1 FROM projects WHERE user_id = $1 AND id = ANY($2))
                         OR EXISTS (SELECT 1 FROM user_days WHERE user_id = $1 AND project = ANY($2))
                         OR EXISTS (SELECT 1 FROM token_hours WHERE user_id = $1 AND project = ANY($2))
                         OR EXISTS (SELECT 1 FROM hackatime_days WHERE user_id = $1 AND project = ANY($2))",
                    &[&user_id, &ids],
                )
                .await?
                .get(0);
            if !known {
                return Err(err(StatusCode::NOT_FOUND, "no such project"));
            }
            Ok(Target::Project { name, ids })
        }
        _ => Err(bad("Give a first and last day, or a project.")),
    }
}

/// What would go, as the page shows it before asking.
async fn counts(tx: &Transaction<'_>, user_id: i64, target: &Target) -> Res<Value> {
    let row = match target {
        Target::Days { from, to, start, end } => {
            let (first, last) = (from.to_string(), to.to_string());
            tx.query_one(
                "SELECT
                    (SELECT COALESCE(sum(seconds), 0)::float8 FROM user_days WHERE user_id = $1 AND day BETWEEN $2 AND $3 AND class <> 'agent'),
                    (SELECT COALESCE(sum(seconds), 0)::float8 FROM user_days WHERE user_id = $1 AND day BETWEEN $2 AND $3 AND class = 'agent'),
                    (SELECT count(DISTINCT day) FROM user_days WHERE user_id = $1 AND day BETWEEN $2 AND $3),
                    (SELECT count(*) FROM events e JOIN devices d ON d.id = e.device_id WHERE d.user_id = $1 AND e.ts >= $4 AND e.ts < $5),
                    (SELECT count(*) FROM commits WHERE user_id = $1 AND ts >= $4 AND ts < $5),
                    (SELECT count(*) FROM heartbeats WHERE user_id = $1 AND time >= $4 AND time < $5),
                    (SELECT count(*) FROM claims c LEFT JOIN submissions s ON s.id = c.submission_id
                       WHERE COALESCE(c.user_id, s.user_id) = $1 AND c.body::jsonb->>'from' <= $7 AND c.body::jsonb->>'to' >= $6)",
                &[&user_id, from, to, start, end, &first, &last],
            )
            .await?
        }
        Target::Project { ids, .. } => {
            tx.query_one(
                "SELECT
                    (SELECT COALESCE(sum(seconds), 0)::float8 FROM user_days WHERE user_id = $1 AND project = ANY($2) AND class <> 'agent'),
                    (SELECT COALESCE(sum(seconds), 0)::float8 FROM user_days WHERE user_id = $1 AND project = ANY($2) AND class = 'agent'),
                    (SELECT count(DISTINCT day) FROM user_days WHERE user_id = $1 AND project = ANY($2)),
                    (SELECT count(*) FROM events e JOIN devices d ON d.id = e.device_id WHERE d.user_id = $1 AND e.project = ANY($2)),
                    (SELECT count(*) FROM commits WHERE user_id = $1 AND project = ANY($2)),
                    (SELECT count(*) FROM heartbeats WHERE user_id = $1 AND project = ANY($2)),
                    (SELECT count(*) FROM claims c LEFT JOIN submissions s ON s.id = c.submission_id
                       WHERE COALESCE(c.user_id, s.user_id) = $1 AND c.body::jsonb->'projects' ?| $2)",
                &[&user_id, ids],
            )
            .await?
        }
    };
    let mut out = json!({
        "counted_s": row.get::<_, f64>(0), "agent_s": row.get::<_, f64>(1), "days": row.get::<_, i64>(2),
        "events": row.get::<_, i64>(3), "commits": row.get::<_, i64>(4), "heartbeats": row.get::<_, i64>(5),
        "records_kept": row.get::<_, i64>(6),
    });
    match target {
        Target::Days { from, to, .. } => {
            out["from"] = json!(from.to_string());
            out["to"] = json!(to.to_string());
            out["confirm"] = json!(CONFIRM_DAYS);
        }
        Target::Project { name, .. } => {
            out["project"] = json!(name);
            out["confirm"] = json!(name);
        }
    }
    Ok(out)
}

/// The agent time of `spans`, each second to one project.
async fn agent_runs(tx: &Transaction<'_>, user_id: i64) -> Res<Vec<(i64, Piece)>> {
    let rows = tx
        .query(
            "SELECT s.device_id, s.start_ts, s.end_ts, COALESCE(a.canonical, s.project) FROM agent_spans s
             LEFT JOIN project_aliases a ON a.user_id = s.user_id AND a.alias = s.project WHERE s.user_id = $1",
            &[&user_id],
        )
        .await?;
    let pieces = rows
        .iter()
        .map(|r| {
            let piece = Piece { start: r.get(1), end: r.get(2), project: r.get(3), class: "agent".into(), typing_first: false };
            (r.get(0), piece)
        })
        .collect();
    Ok(carve(pieces, |_| 0))
}

/// `gone` widened into the time on each side of it that nothing else was counted in, so that when credit is worked out
/// again, what was deleted can't be handed to a neighbour.
fn widened(gone: &[Interval], kept: &[Interval], at: f64) -> Vec<Interval> {
    let gone = union(gone.to_vec());
    let wide = gone
        .iter()
        .map(|&(a, b)| {
            let before = kept.iter().filter(|k| k.0 < a).map(|k| k.1.min(a)).fold(a - BESIDE, f64::max);
            let after = kept.iter().filter(|k| k.1 > b).map(|k| k.0.max(b)).fold(b + BESIDE, f64::min);
            (before.min(a), after.min(at).max(b))
        })
        .collect();
    union(wide)
}

/// Cuts `mask` out of one table of stretches, whoever's project they are.
async fn cut_out(tx: &Transaction<'_>, table: &str, user_id: i64, mask: &[Interval]) -> Res<()> {
    let (Some(first), Some(last)) = (mask.first(), mask.last()) else { return Ok(()) };
    let rows = tx
        .query(
            &format!("SELECT ctid::text, start_ts, end_ts FROM {table} WHERE user_id = $1 AND end_ts > $2 AND start_ts < $3"),
            &[&user_id, &first.0, &last.1],
        )
        .await?;
    let (mut old, mut rows_kept, mut starts, mut ends) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for r in &rows {
        let (id, span): (String, Interval) = (r.get(0), (r.get(1), r.get(2)));
        let kept = outside(span, mask);
        if kept == [span] {
            continue;
        }
        for (start, end) in kept {
            rows_kept.push(id.clone());
            starts.push(start);
            ends.push(end);
        }
        old.push(id);
    }
    let extra = if table == "spans" { ", class, rule" } else { "" };
    let more = if table == "spans" { ", t.class, t.rule" } else { "" };
    tx.execute(
        &format!(
            "INSERT INTO {table} (device_id, user_id, start_ts, end_ts, project{extra})
             SELECT t.device_id, t.user_id, x.s, x.e, t.project{more}
             FROM unnest($1::text[], $2::float8[], $3::float8[]) AS x(id, s, e) JOIN {table} t ON t.ctid = x.id::tid"
        ),
        &[&rows_kept, &starts, &ends],
    )
    .await?;
    tx.execute(&format!("DELETE FROM {table} WHERE ctid = ANY($1::text[]::tid[])"), &[&old]).await?;
    Ok(())
}

async fn hold(tx: &Transaction<'_>, user_id: i64, kind: &str, stretches: &[Interval]) -> Res<()> {
    let (starts, ends): (Vec<f64>, Vec<f64>) = stretches.iter().copied().unzip();
    tx.execute(
        "INSERT INTO deleted_history (user_id, kind, start_ts, end_ts) SELECT $1, $2, s, e FROM unnest($3::float8[], $4::float8[]) AS x(s, e)",
        &[&user_id, &kind, &starts, &ends],
    )
    .await?;
    Ok(())
}

/// Removes pictures and requests about some stretches. A decided request keeps its decision. Returns the ids whose
/// picture folders are to be removed.
async fn evidence(tx: &Transaction<'_>, user_id: i64, about: &[Interval]) -> Res<Vec<i64>> {
    let (starts, ends): (Vec<f64>, Vec<f64>) = about.iter().copied().unzip();
    let ids: Vec<i64> = tx
        .query(
            "SELECT id FROM proof_requests r WHERE user_id = $1
             AND EXISTS (SELECT 1 FROM unnest($2::float8[], $3::float8[]) AS x(s, e) WHERE r.start_ts < x.e AND r.end_ts > x.s)",
            &[&user_id, &starts, &ends],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    tx.execute("DELETE FROM proof_pictures WHERE request_id = ANY($1)", &[&ids]).await?;
    tx.execute(
        "DELETE FROM proof_requests r WHERE id = ANY($1) AND decision IS NULL
         AND NOT EXISTS (SELECT 1 FROM proof_answers a WHERE a.request_id = r.id)",
        &[&ids],
    )
    .await?;
    tx.execute("UPDATE proof_requests SET purged_at = COALESCE(purged_at, now()) WHERE id = ANY($1)", &[&ids]).await?;
    Ok(ids)
}

async fn remove_days(tx: &Transaction<'_>, user_id: i64, (from, to): (NaiveDate, NaiveDate), (start, end): Interval, at: f64) -> Res<Vec<i64>> {
    let kept: Vec<Interval> = union(
        carved(&**tx, user_id, start - BESIDE, end + BESIDE).await?.iter().flat_map(|s| outside((s.start, s.end), &[(start, end)])).collect(),
    );
    let held = widened(&[(start, end)], &kept, at);
    tx.execute(
        "INSERT INTO deleted_history (user_id, kind, start_ts, end_ts, from_day, to_day) VALUES ($1, 'range', $2, $3, $4, $5)",
        &[&user_id, &start, &end, &from, &to],
    )
    .await?;
    hold(tx, user_id, "held", &held).await?;
    for table in ["spans", "agent_spans", "reading_review_gaps"] {
        cut_out(tx, table, user_id, &[(start, end)]).await?;
    }
    tx.execute("DELETE FROM events e USING devices d WHERE d.id = e.device_id AND d.user_id = $1 AND e.ts >= $2 AND e.ts < $3", &[&user_id, &start, &end])
        .await?;
    tx.execute("DELETE FROM heartbeats WHERE user_id = $1 AND time >= $2 AND time < $3", &[&user_id, &start, &end]).await?;
    tx.execute("DELETE FROM commits WHERE user_id = $1 AND ts >= $2 AND ts < $3", &[&user_id, &start, &end]).await?;
    tx.execute(
        "DELETE FROM token_hours WHERE user_id = $1 AND hour < to_timestamp($3) AND hour > to_timestamp($2) - interval '1 hour'",
        &[&user_id, &start, &end],
    )
    .await?;
    for table in ["user_days", "user_tool_days", "hackatime_days"] {
        tx.execute(&format!("DELETE FROM {table} WHERE user_id = $1 AND day BETWEEN $2 AND $3"), &[&user_id, &from, &to]).await?;
    }
    tx.execute("DELETE FROM hackatime_sent WHERE user_id = $1 AND start_ts >= $2 AND end_ts <= $3", &[&user_id, &start, &end]).await?;
    // A project only ever seen in those days goes. A hidden one stays, so that new work in it starts hidden.
    let vanished: Vec<String> = tx
        .query(
            "DELETE FROM projects WHERE user_id = $1 AND NOT hidden AND first_seen >= $2 AND last_seen < $3 RETURNING id",
            &[&user_id, &start, &end],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    for table in ["project_labels", "project_shares", "badges"] {
        tx.execute(&format!("DELETE FROM {table} WHERE user_id = $1 AND project = ANY($2)"), &[&user_id, &vanished]).await?;
    }
    // What is left of the others no longer says when in those days they were worked on.
    tx.execute(
        "UPDATE projects SET first_seen = CASE WHEN first_seen >= $2 AND first_seen < $3 AND last_seen >= $3 THEN $3 ELSE first_seen END,
             last_seen = CASE WHEN last_seen >= $2 AND last_seen < $3 AND first_seen < $2 THEN $2 ELSE last_seen END
         WHERE user_id = $1",
        &[&user_id, &start, &end],
    )
    .await?;
    evidence(tx, user_id, &[(start, end)]).await
}

async fn remove_project(tx: &Transaction<'_>, user_id: i64, name: &str, ids: &[String], at: f64) -> Res<Vec<i64>> {
    let own = |p: &Option<String>| p.as_deref() == Some(name);
    // The seconds this project holds, each second counted once as the totals have it.
    let all = carved(&**tx, user_id, 0.0, FOREVER).await?;
    let credit: Vec<Interval> = union(all.iter().filter(|s| own(&s.project)).map(|s| (s.start, s.end)).collect());
    let agents = agent_runs(tx, user_id).await?;
    let agent: Vec<Interval> = union(agents.iter().filter(|(_, p)| own(&p.project)).map(|(_, p)| (p.start, p.end)).collect());
    let others: Vec<Interval> = union(all.iter().filter(|s| !own(&s.project)).flat_map(|s| outside((s.start, s.end), &credit)).collect());
    let held = widened(&credit, &others, at);

    tx.execute(
        "INSERT INTO deleted_history (user_id, kind, project, end_ts) SELECT $1, 'project', id, $3 FROM unnest($2::text[]) AS x(id)",
        &[&user_id, &ids, &at],
    )
    .await?;
    hold(tx, user_id, "held", &held).await?;
    hold(tx, user_id, "held_agent", &agent).await?;
    for table in ["spans", "agent_spans", "reading_review_gaps"] {
        tx.execute(&format!("DELETE FROM {table} WHERE user_id = $1 AND project = ANY($2)"), &[&user_id, &ids]).await?;
    }
    // Where computers overlapped, the other project did not have these seconds, and does not get them now.
    cut_out(tx, "spans", user_id, &credit).await?;
    cut_out(tx, "agent_spans", user_id, &agent).await?;
    tx.execute("DELETE FROM events e USING devices d WHERE d.id = e.device_id AND d.user_id = $1 AND e.project = ANY($2)", &[&user_id, &ids])
        .await?;
    for table in ["heartbeats", "commits", "token_hours", "user_days", "user_tool_days", "hackatime_days", "project_labels", "project_shares", "badges", "goals"] {
        tx.execute(&format!("DELETE FROM {table} WHERE user_id = $1 AND project = ANY($2)"), &[&user_id, &ids]).await?;
    }
    tx.execute("DELETE FROM projects WHERE user_id = $1 AND id = ANY($2)", &[&user_id, &ids]).await?;
    tx.execute("DELETE FROM project_links WHERE user_id = $1 AND (from_id = ANY($2) OR to_id = ANY($2))", &[&user_id, &ids]).await?;
    tx.execute("DELETE FROM project_aliases WHERE user_id = $1 AND (alias = ANY($2) OR canonical = ANY($2))", &[&user_id, &ids]).await?;
    evidence(tx, user_id, &credit).await
}

async fn preview_body(st: &St, s: Option<Session>, asked: Asked) -> Res<Value> {
    let u = signed(s)?.user;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let target = target(&tx, u.id, u.tz(), &asked, now()).await?;
    counts(&tx, u.id, &target).await
}

async fn preview(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<Asked>) -> Response {
    reply(preview_body(&st, s, q).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteRequest {
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    to: Option<String>,
    #[serde(default)]
    project: Option<String>,
    confirm: String,
    csrf: String,
}

async fn delete_body(st: &St, s: Option<Session>, req: DeleteRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let user_id = s.user.id;
    let asked = Asked { from: req.from, to: req.to, project: req.project };
    limits::check(st, Bucket::Delete, &user_id.to_string())?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // The lock every upload and merge takes, so nothing arrives or moves halfway through.
    let tz = lock_user(&tx, user_id).await?;
    let at = now();
    let target = target(&tx, user_id, tz, &asked, at).await?;
    let mut answer = counts(&tx, user_id, &target).await?;
    let needed = answer["confirm"].as_str().unwrap_or_default();
    if req.confirm.trim() != needed {
        let message = match target {
            Target::Days { .. } => "Type delete to confirm.",
            Target::Project { .. } => "Type the project's name exactly to confirm.",
        };
        return Err(err(StatusCode::BAD_REQUEST, message));
    }
    let (what, pictures) = match &target {
        Target::Days { from, to, start, end } => ("days", remove_days(&tx, user_id, (*from, *to), (*start, *end), at).await?),
        Target::Project { name, ids } => ("project", remove_project(&tx, user_id, name, ids, at).await?),
    };
    // Webhook summaries still stored may carry what was deleted.
    tx.execute(
        "DELETE FROM webhook_deliveries d USING webhook_endpoints e
         WHERE e.id = d.endpoint_id AND e.user_id = $1 AND d.event IN ('day.summary', 'week.summary')",
        &[&user_id],
    )
    .await?;
    audit::log(&tx, Some(user_id), "history.delete", Some(user_id), json!({ "what": what })).await?;
    tx.commit().await?;
    drop(c);
    if let Some(dir) = st.config.proof_dir.as_deref() {
        for id in pictures {
            // The purge job removes any folder this misses.
            let _ = tokio::fs::remove_dir_all(proof::folder(dir, id)).await;
        }
    }
    st.boards.invalidate().await;
    live::publish(st, user_id);
    if let Some(fields) = answer.as_object_mut() {
        fields.remove("confirm");
        fields.insert("ok".into(), json!(true));
    }
    Ok(answer)
}

async fn delete(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<DeleteRequest>) -> Response {
    reply(delete_body(&st, s, req).await)
}

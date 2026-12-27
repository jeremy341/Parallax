//! The reviewer's side of proof. Only what a device has sent is visible, only to staff, and every look is logged.

use axum::extract::{Form, Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use super::review::ReviewAccess;
use crate::util::{clean, err, now, Res};
use crate::{audit, proof, St};

const LISTED: i64 = 50;
const NOTE_MAX: usize = 2000;
/// Pictures further apart than this do not cover the time between them (`pictures_v1`).
const COVERS_MS: i64 = 15_000;

pub(crate) fn covered_secs(at_ms: &[i64]) -> i64 {
    at_ms.windows(2).map(|p| p[1] - p[0]).filter(|gap| *gap <= COVERS_MS).sum::<i64>() / 1000
}

pub async fn requests(State(st): State<St>, _: ReviewAccess, Path(username): Path<String>) -> Res<Json<Value>> {
    let c = st.pool.get().await?;
    let user = c
        .query_opt("SELECT id, proof_since FROM users WHERE username = lower($1)", &[&username])
        .await?
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "no such user"))?;
    let (user_id, since): (i64, Option<f64>) = (user.get(0), user.get(1));
    let rows = c
        .query(
            "SELECT r.id, r.reason, r.start_ts, r.end_ts, r.due_ts, r.sent_at IS NOT NULL, r.decision, r.note,
                    r.purged_at IS NOT NULL,
                    CASE WHEN r.sent_at IS NOT NULL THEN
                        (SELECT array_agg(p.at_ms ORDER BY p.at_ms) FROM proof_pictures p WHERE p.request_id = r.id) END
             FROM proof_requests r WHERE r.user_id = $1 ORDER BY r.id DESC LIMIT $2",
            &[&user_id, &LISTED],
        )
        .await?;
    let now = now();
    let requests: Vec<Value> = rows
        .iter()
        .map(|r| {
            let reason: &str = r.get(1);
            let due: f64 = r.get(4);
            let pictures: Vec<i64> = r.get::<_, Option<Vec<i64>>>(9).unwrap_or_default();
            json!({
                "id": r.get::<_, i64>(0),
                "reason": reason,
                "why": proof::explain(reason),
                "start_ms": (r.get::<_, f64>(2) * 1000.0) as i64,
                "end_ms": (r.get::<_, f64>(3) * 1000.0) as i64,
                "status": proof::status(r.get(5), r.get(6), r.get(8), due, now),
                "note": r.get::<_, Option<&str>>(7),
                "covered_secs": covered_secs(&pictures),
                "pictures": pictures,
            })
        })
        .collect();
    Ok(Json(json!({ "on_since_ms": since.map(|s| (s * 1000.0) as i64), "requests": requests })))
}

pub async fn picture(State(st): State<St>, access: ReviewAccess, Path((id, at_ms)): Path<(i64, i64)>) -> Res<Response> {
    serve(&st, access.session.user.id, id, at_ms).await
}

/// The caller has checked that `reviewer` may see this request.
pub(crate) async fn serve(st: &St, reviewer: i64, id: i64, at_ms: i64) -> Res<Response> {
    let gone = || err(StatusCode::NOT_FOUND, "no such picture");
    let dir = st.config.proof_dir.as_deref().ok_or_else(gone)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let r = tx
        .query_opt(
            "SELECT p.mime, r.user_id FROM proof_pictures p JOIN proof_requests r ON r.id = p.request_id
             WHERE r.id = $1 AND p.at_ms = $2 AND r.sent_at IS NOT NULL AND r.purged_at IS NULL",
            &[&id, &at_ms],
        )
        .await?
        .ok_or_else(gone)?;
    let (mime, owner): (String, i64) = (r.get(0), r.get(1));
    let bytes = tokio::fs::read(proof::file(dir, id, at_ms)).await.map_err(|_| gone())?;
    // A request has hundreds of pictures: one line an hour for each reviewer says that they were looked at. A page asks
    // for many at once, so they take turns, or each would write its own.
    tx.execute("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))", &[&format!("proof.view:{reviewer}:{id}")]).await?;
    let logged = tx
        .query_opt(
            "SELECT 1 FROM audit_log WHERE target_user_id = $1 AND action = 'proof.view' AND actor_id = $2
             AND detail->>'request' = $3 AND at > now() - interval '1 hour' LIMIT 1",
            &[&owner, &reviewer, &id.to_string()],
        )
        .await?;
    if logged.is_none() && reviewer != owner {
        audit::log(&tx, Some(reviewer), "proof.view", Some(owner), json!({ "request": id })).await?;
    }
    tx.commit().await?;
    Ok(([(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, "private, no-store".to_string())], bytes).into_response())
}

#[derive(Deserialize)]
pub struct Decision {
    csrf: String,
    decision: String,
    #[serde(default)]
    note: String,
}

/// Records what a reviewer made of the pictures. It changes no counted time and no trust level.
pub async fn decide(State(st): State<St>, access: ReviewAccess, Path(id): Path<i64>, Form(f): Form<Decision>) -> Res<Json<Value>> {
    let s = access.session;
    s.check_csrf(&f.csrf)?;
    answer(&st, s.user.id, id, &f.decision, &f.note, true).await?;
    Ok(Json(json!({ "saved": true })))
}

/// The caller has checked that `reviewer` may answer this request. Without `replace`, an answer someone else gave
/// stands.
pub(crate) async fn answer(st: &St, reviewer: i64, id: i64, decision: &str, note: &str, replace: bool) -> Res<()> {
    if !matches!(decision, "ok" | "not_ok") {
        return Err(err(StatusCode::BAD_REQUEST, "decision must be ok or not_ok"));
    }
    let note = clean(note, NOTE_MAX);
    let note = (!note.is_empty()).then_some(note);
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let request = tx
        .query_opt(
            "SELECT user_id, decision IS NOT NULL AND decided_by IS DISTINCT FROM $2 FROM proof_requests
             WHERE id = $1 AND sent_at IS NOT NULL AND purged_at IS NULL FOR UPDATE",
            &[&id, &reviewer],
        )
        .await?
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "nothing was sent for this request"))?;
    let (owner, answered): (i64, bool) = (request.get(0), request.get(1));
    if answered && !replace {
        return Err(err(StatusCode::CONFLICT, "this has already been answered"));
    }
    if owner == reviewer {
        return Err(err(StatusCode::FORBIDDEN, "ask another reviewer to check your own pictures"));
    }
    tx.execute(
        "UPDATE proof_requests SET decision = $2, note = $3, decided_at = now(), decided_by = $4 WHERE id = $1",
        &[&id, &decision, &note, &reviewer],
    )
    .await?;
    audit::log(&tx, Some(reviewer), "proof.decide", Some(owner), json!({ "request": id, "decision": decision })).await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::covered_secs;

    #[test]
    fn only_pictures_close_together_cover_time() {
        assert_eq!(covered_secs(&[]), 0);
        assert_eq!(covered_secs(&[5_000]), 0);
        assert_eq!(covered_secs(&[0, 10_000, 25_000, 60_000, 70_000]), 35);
    }
}

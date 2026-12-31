//! A device's side of proof: what it is asked for, and sending the pictures. Nobody else can see a picture until the
//! device has sent the whole request, and until then it can take them back.

use axum::body::Bytes;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::device::{self, Device};
use crate::util::{err, now, AppError, Res};
use crate::{audit, intake, proof, St};

/// The largest picture the recorder can make is well under this.
pub const PICTURE_BYTES: usize = 4 * 1024 * 1024;
const LISTED: i64 = 20;
/// What one account's pictures may take while no reviewer has answered them.
const ACCOUNT_BYTES: i64 = 512 * 1024 * 1024;

/// Where the pictures go, or "not found" on a server that asks for none.
fn dir(st: &St) -> Res<&std::path::Path> {
    st.config.proof_dir.as_deref().ok_or_else(|| err(StatusCode::NOT_FOUND, "proof is not set up on this server"))
}

pub async fn list(State(st): State<St>, h: HeaderMap) -> Res<Json<Value>> {
    dir(&st)?;
    let d = device::auth(&st, &h).await?;
    let c = st.pool.get().await?;
    let on: bool = c.query_one("SELECT proof_since IS NOT NULL FROM users WHERE id = $1", &[&d.user_id]).await?.get(0);
    let now = now();
    let requests: Vec<Value> = c
        .query(
            // The person's computer shows one answer: the site's, else the newest a program gave, without its note.
            "SELECT r.id, r.reason, r.start_ts, r.end_ts, r.due_ts, r.sent_at IS NOT NULL, coalesce(r.decision, a.decision),
                    r.note, r.purged_at IS NOT NULL, (SELECT count(*) FROM proof_pictures p WHERE p.request_id = r.id)
             FROM proof_requests r
             LEFT JOIN LATERAL (SELECT decision FROM proof_answers WHERE request_id = r.id ORDER BY answered_at DESC LIMIT 1) a
                 ON TRUE
             WHERE r.device_id = $1 ORDER BY r.id DESC LIMIT $2",
            &[&d.id, &LISTED],
        )
        .await?
        .iter()
        .map(|r| {
            let reason: &str = r.get(1);
            let (start, end, due): (f64, f64, f64) = (r.get(2), r.get(3), r.get(4));
            json!({
                "id": r.get::<_, i64>(0),
                "reason": reason,
                "why": proof::explain(reason),
                "start_ms": (start * 1000.0) as i64,
                "end_ms": (end * 1000.0) as i64,
                "due_ms": (due * 1000.0) as i64,
                "status": proof::status(r.get(5), r.get(6), r.get(8), due, now),
                "note": r.get::<_, Option<&str>>(7),
                "pictures": r.get::<_, i64>(9),
            })
        })
        .collect();
    Ok(Json(json!({ "on": on, "requests": requests })))
}

#[derive(Deserialize)]
pub struct Switch {
    on: bool,
}

/// Turns checks on or off for the account. Only time from now on is ever asked about. Turning them off stops new
/// requests; the ones already made stay, so that switching off and on again does not clear them.
pub async fn set(State(st): State<St>, h: HeaderMap, Json(r): Json<Switch>) -> Res<Json<Value>> {
    dir(&st)?;
    let d = device::auth(&st, &h).await?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let changed = if r.on {
        tx.execute("UPDATE users SET proof_since = $2, proof_checked = NULL WHERE id = $1 AND proof_since IS NULL", &[&d.user_id, &now()]).await?
    } else {
        tx.execute("UPDATE users SET proof_since = NULL WHERE id = $1 AND proof_since IS NOT NULL", &[&d.user_id]).await?
    };
    if changed > 0 {
        let action = if r.on { "proof.on" } else { "proof.off" };
        audit::log(&tx, Some(d.user_id), action, Some(d.user_id), json!({})).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "on": r.on })))
}

fn image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else {
        None
    }
}

/// Why a request of this device takes no changes: it is not there, or it is past them.
fn unchangeable(sent: bool, purged: bool, due: f64) -> Option<AppError> {
    if sent {
        Some(err(StatusCode::CONFLICT, "already sent"))
    } else if purged || due <= now() {
        Some(err(StatusCode::GONE, "this request has run out"))
    } else {
        None
    }
}

fn missing() -> AppError {
    err(StatusCode::NOT_FOUND, "no such request on this computer")
}

/// Stores one picture taken at `at_ms`. Sending it again replaces it.
pub async fn picture(State(st): State<St>, Path((id, at_ms)): Path<(i64, i64)>, req: Request) -> Response {
    let (parts, body) = req.into_parts();
    let checked = async {
        dir(&st)?;
        device::auth(&st, &parts.headers).await
    };
    let d = match checked.await {
        Ok(d) => d,
        Err(e) => {
            intake::discard(body, PICTURE_BYTES).await;
            return e.into_response();
        }
    };
    let Some(_slot) = st.proof_uploads.try_enter(d.user_id) else {
        intake::discard(body, PICTURE_BYTES).await;
        let mut busy = err(StatusCode::SERVICE_UNAVAILABLE, "busy");
        busy.retry_after = Some(5);
        return busy.into_response();
    };
    let stored = async { store(&st, &d, id, at_ms, &intake::read(&parts.headers, body, PICTURE_BYTES).await?).await };
    match stored.await {
        Ok(count) => Json(json!({ "pictures": count })).into_response(),
        Err(e) => e.into_response(),
    }
}

async fn store(st: &St, d: &Device, id: i64, at_ms: i64, bytes: &[u8]) -> Res<i64> {
    let dir = dir(st)?;
    let mime = image_type(bytes).ok_or_else(|| err(StatusCode::UNSUPPORTED_MEDIA_TYPE, "a picture must be PNG or JPEG"))?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // The lock keeps the count right, and keeps a send from passing a picture that is still being written.
    let r = tx
        .query_opt(
            "SELECT start_ts, end_ts, sent_at IS NOT NULL, purged_at IS NOT NULL, due_ts FROM proof_requests
             WHERE id = $1 AND device_id = $2 FOR UPDATE",
            &[&id, &d.id],
        )
        .await?
        .ok_or_else(missing)?;
    if let Some(e) = unchangeable(r.get(2), r.get(3), r.get(4)) {
        return Err(e);
    }
    let (start, end): (f64, f64) = (r.get(0), r.get(1));
    if at_ms < (start * 1000.0) as i64 || at_ms > (end * 1000.0) as i64 {
        return Err(err(StatusCode::BAD_REQUEST, "this picture was not taken in the minutes asked for"));
    }
    // The recorder takes one picture every ten seconds, more often for a moment after it starts.
    let most = ((end - start) / 5.0) as i64 + 60;
    let others: i64 = tx.query_one("SELECT count(*) FROM proof_pictures WHERE request_id = $1 AND at_ms <> $2", &[&id, &at_ms]).await?.get(0);
    if others >= most {
        return Err(err(StatusCode::PAYLOAD_TOO_LARGE, "more pictures than these minutes can hold"));
    }
    let r = tx
        .query_one(
            "SELECT COALESCE(sum(p.bytes), 0)::bigint,
                    COALESCE(sum(p.bytes) FILTER (WHERE r.user_id = $1 AND r.decided_at IS NULL), 0)::bigint
             FROM proof_pictures p JOIN proof_requests r ON r.id = p.request_id",
            &[&d.user_id],
        )
        .await?;
    let (all, waiting): (i64, i64) = (r.get(0), r.get(1));
    if all + bytes.len() as i64 > st.config.proof_max_bytes {
        return Err(err(StatusCode::INSUFFICIENT_STORAGE, "the server has no room for more pictures"));
    }
    if waiting + bytes.len() as i64 > ACCOUNT_BYTES {
        return Err(err(StatusCode::PAYLOAD_TOO_LARGE, "your pictures waiting for a reviewer take too much room"));
    }
    let folder = proof::folder(dir, id);
    tokio::fs::create_dir_all(&folder).await?;
    let part = folder.join(format!("{at_ms}.part"));
    tokio::fs::write(&part, bytes).await?;
    tokio::fs::rename(&part, proof::file(dir, id, at_ms)).await?;
    tx.execute(
        "INSERT INTO proof_pictures (request_id, at_ms, bytes, mime) VALUES ($1, $2, $3, $4)
         ON CONFLICT (request_id, at_ms) DO UPDATE SET bytes = excluded.bytes, mime = excluded.mime",
        &[&id, &at_ms, &(bytes.len() as i32), &mime],
    )
    .await?;
    tx.commit().await?;
    Ok(others + 1)
}

/// Hands the pictures of a request over to reviewers.
#[derive(Deserialize, Default)]
struct SendForm {
    /// The version of the Send text the person saw. Left out by a tracker whose text said less.
    #[serde(default)]
    terms: i32,
}

pub async fn send(State(st): State<St>, h: HeaderMap, Path(id): Path<i64>, body: Bytes) -> Res<Json<Value>> {
    dir(&st)?;
    let form: SendForm = serde_json::from_slice(&body).unwrap_or_default();
    let d = device::auth(&st, &h).await?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let r = tx
        .query_opt(
            "SELECT sent_at IS NOT NULL, purged_at IS NOT NULL, due_ts FROM proof_requests WHERE id = $1 AND device_id = $2 FOR UPDATE",
            &[&id, &d.id],
        )
        .await?
        .ok_or_else(missing)?;
    if let Some(e) = unchangeable(r.get(0), r.get(1), r.get(2)) {
        return Err(e);
    }
    let pictures: i64 = tx.query_one("SELECT count(*) FROM proof_pictures WHERE request_id = $1", &[&id]).await?.get(0);
    if pictures < 2 {
        return Err(err(StatusCode::CONFLICT, "add at least two pictures first"));
    }
    // Never more than the person could have seen, so a later version is not granted by guessing it.
    let terms = form.terms.clamp(0, 1);
    tx.execute("UPDATE proof_requests SET sent_at = now(), send_terms = $2 WHERE id = $1", &[&id, &terms]).await?;
    audit::log(&tx, Some(d.user_id), "proof.send", Some(d.user_id), json!({ "request": id, "pictures": pictures })).await?;
    tx.commit().await?;
    Ok(Json(json!({ "status": "sent" })))
}

/// Takes the pictures back, for as long as no reviewer has answered.
pub async fn withdraw(State(st): State<St>, h: HeaderMap, Path(id): Path<i64>) -> Res<Json<Value>> {
    let dir = dir(&st)?;
    let d = device::auth(&st, &h).await?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let r = tx
        .query_opt("SELECT decision IS NOT NULL FROM proof_requests WHERE id = $1 AND device_id = $2 FOR UPDATE", &[&id, &d.id])
        .await?
        .ok_or_else(missing)?;
    // Asked after the lock, so an answer written while it was waited for is seen.
    let answered: bool = tx.query_one("SELECT EXISTS (SELECT 1 FROM proof_answers WHERE request_id = $1)", &[&id]).await?.get(0);
    if r.get::<_, bool>(0) || answered {
        return Err(err(StatusCode::CONFLICT, "a reviewer has already answered"));
    }
    tx.execute("DELETE FROM proof_pictures WHERE request_id = $1", &[&id]).await?;
    tx.execute("UPDATE proof_requests SET sent_at = NULL, send_terms = 0 WHERE id = $1", &[&id]).await?;
    match tokio::fs::remove_dir_all(proof::folder(dir, id)).await {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
        _ => {}
    }
    tx.commit().await?;
    Ok(Json(json!({ "status": "withdrawn" })))
}

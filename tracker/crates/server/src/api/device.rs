use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use parallax_core::pkce;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::audit;
use crate::limits::{self, Bucket};
use crate::util::{bearer, clean, err, hash, random_token, user_code, Res};
use crate::webhooks;
use crate::St;

const CODE_SECS: f64 = 900.0;
/// Computers that can be connected to one account at once. Signing in past this disconnects the one unheard from longest.
pub const MAX_ACTIVE_DEVICES: i64 = 25;

pub struct Device {
    pub id: i64,
    pub user_id: i64,
    pub token_hash: String,
    pub client_version: Option<String>,
}

pub async fn auth(st: &St, h: &HeaderMap) -> Res<Device> {
    let tok = bearer(h).filter(|t| t.len() <= 128).ok_or_else(|| err(StatusCode::UNAUTHORIZED, "missing device token"))?;
    let token_hash = hash(&tok);
    let c = st.pool.get().await?;
    let r = c
        .query_opt(
            "SELECT d.id, d.user_id, d.client_version, u.trust = 'banned' FROM devices d JOIN users u ON u.id = d.user_id
             WHERE d.token_hash = $1 AND d.revoked_at IS NULL",
            &[&token_hash],
        )
        .await?
        .ok_or_else(|| err(StatusCode::UNAUTHORIZED, "unknown or revoked device token"))?;
    // Not 401: a device told that stops until someone signs in again, and keeps trying this way, so a lifted ban resumes it.
    if r.get(3) {
        return Err(banned());
    }
    Ok(Device { id: r.get(0), user_id: r.get(1), client_version: r.get(2), token_hash })
}

fn banned() -> crate::util::AppError {
    err(StatusCode::FORBIDDEN, "this account is banned")
}

pub async fn tracking_preferences(State(st): State<St>, h: HeaderMap) -> Res<Response> {
    let d = auth(&st, &h).await?;
    let c = st.pool.get().await?;
    let reading: bool = c.query_one("SELECT markdown_reading FROM users WHERE id = $1", &[&d.user_id]).await?.get(0);
    // The tracker leaves these out where someone else may see the screen, so every name one of them has gone by is listed.
    let hidden: Vec<String> = c
        .query(
            "SELECT id FROM projects WHERE user_id = $1 AND hidden
             UNION SELECT a.alias FROM project_aliases a JOIN projects p ON p.user_id = a.user_id AND p.id = a.canonical
             WHERE a.user_id = $1 AND p.hidden
             ORDER BY 1",
            &[&d.user_id],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    let body = json!({ "markdown_reading": reading, "hidden_projects": hidden });
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(body)).into_response())
}

pub fn client_version(h: &HeaderMap) -> Option<String> {
    let ua = h.get(header::USER_AGENT)?.to_str().ok()?;
    let v = ua.split_whitespace().find_map(|t| t.strip_prefix("parallaxd/").or_else(|| t.strip_prefix("parallax/")))?;
    let ok = !v.is_empty() && v.len() <= 32 && v.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'));
    ok.then(|| v.to_string())
}

fn name_and_os(name: &str, os: &str) -> (String, String) {
    (Some(clean(name, 64)).filter(|n| !n.is_empty()).unwrap_or_else(|| "computer".into()), clean(os, 16))
}

/// What a computer gets when it signs in.
struct Minted {
    token: String,
    username: String,
    /// The computer got a device it had before, and uploads go on from where they stopped.
    resumed: bool,
}

struct New<'a> {
    name: &'a str,
    os: &'a str,
    version: &'a Option<String>,
    /// The last event the computer uploaded, to anyone.
    last_hash: Option<&'a str>,
}

/// A computer signing in again gets its device back: the one of this account that ends on the last event the computer
/// uploaded, with a new token and with whatever disconnected it undone. Otherwise every sign-in would make another
/// device and the computer would send its whole log again.
async fn mint(tx: &tokio_postgres::Transaction<'_>, user_id: i64, new: New<'_>) -> Res<Minted> {
    let token = random_token("kd_")?;
    let token_hash = hash(&token);
    let banned_account: bool = tx.query_one("SELECT trust = 'banned' FROM users WHERE id = $1", &[&user_id]).await?.get(0);
    if banned_account {
        return Err(banned());
    }
    // The user row before any device row, as an upload takes them, so the two can't wait for each other. It also keeps two
    // sign-ins from both fitting under the limit.
    tx.execute("SELECT 1 FROM users WHERE id = $1 FOR NO KEY UPDATE", &[&user_id]).await?;
    let last = new.last_hash.filter(|h| !h.is_empty() && h.len() <= 128 && h.bytes().all(|b| b.is_ascii_alphanumeric()));
    let resumed = match last {
        Some(last) => {
            tx.execute(
                "UPDATE devices SET token_hash = $3, revoked_at = NULL, client_version = COALESCE($4, client_version), last_seen_at = now()
                 WHERE id = (SELECT id FROM devices WHERE user_id = $1 AND head = $2 AND unlinked_at IS NULL
                             ORDER BY revoked_at IS NOT NULL, id DESC LIMIT 1 FOR UPDATE)",
                &[&user_id, &last, &token_hash, new.version],
            )
            .await?
                == 1
        }
        None => false,
    };
    if !resumed {
        tx.execute(
            "INSERT INTO devices (user_id, token_hash, name, os, client_version, last_seen_at) VALUES ($1, $2, $3, $4, $5, now())",
            &[&user_id, &token_hash, &new.name, &new.os, new.version],
        )
        .await?;
    }
    // Queued for signed webhooks in this transaction, so the event exists only if the sign-in commits.
    webhooks::queue_for_user(tx, user_id, "device.connected", json!({ "device": { "name": new.name, "os": new.os } })).await?;
    // A device whose row something else holds right now is skipped rather than waited for.
    let retired = tx
        .query(
            "UPDATE devices SET revoked_at = now() WHERE id IN (
                SELECT id FROM devices WHERE id IN (
                    SELECT id FROM devices WHERE user_id = $1 AND revoked_at IS NULL AND token_hash <> $2
                    ORDER BY COALESCE(last_seen_at, created_at) DESC, id DESC OFFSET $3)
                FOR UPDATE SKIP LOCKED)
             RETURNING name, os",
            &[&user_id, &token_hash, &(MAX_ACTIVE_DEVICES - 1)],
        )
        .await?;
    if !retired.is_empty() {
        audit::log(tx, Some(user_id), "device.retire", Some(user_id), json!({ "count": retired.len(), "limit": MAX_ACTIVE_DEVICES })).await?;
        for device in &retired {
            let (name, os): (String, String) = (device.get(0), device.get(1));
            webhooks::queue_for_user(tx, user_id, "device.retired", json!({ "device": { "name": name, "os": os } })).await?;
        }
    }
    let username: String = tx.query_one("SELECT username FROM users WHERE id = $1", &[&user_id]).await?.get(0);
    Ok(Minted { token, username, resumed })
}

#[derive(Deserialize)]
pub struct StartReq {
    name: String,
    os: String,
    #[allow(dead_code)]
    #[serde(default)]
    utc_offset_min: i32,
}

pub async fn start(State(st): State<St>, h: HeaderMap, ext: axum::http::Extensions, Json(r): Json<StartReq>) -> Res<Json<Value>> {
    let ip = limits::client_ip(&ext, &h, &st.config.trusted_proxies);
    limits::check(&st, Bucket::DeviceStart, &limits::ip_key(ip))?;
    let (name, os) = name_and_os(&r.name, &r.os);
    let code = user_code()?;
    let poll = random_token("poll_")?;
    let c = st.pool.get().await?;
    c.execute(
        "INSERT INTO device_codes (user_code, poll_hash, name, os, client_version, expires_at)
         VALUES ($1, $2, $3, $4, $5, now() + make_interval(secs => $6))",
        &[&code, &hash(&poll), &name, &os, &client_version(&h), &CODE_SECS],
    )
    .await?;
    Ok(Json(json!({
        "user_code": code,
        "poll_token": poll,
        // No code in the link: the person types the one their own computer shows, so a link someone else sends them can't
        // pre-fill a stranger's.
        "verify_url": format!("{}/device", st.config.public_url),
        "interval": 3,
        "expires_in": CODE_SECS as u64,
    })))
}

#[derive(Deserialize)]
pub struct PollReq {
    poll_token: String,
    #[serde(default)]
    last_hash: Option<String>,
}

fn gone() -> Response {
    (StatusCode::GONE, Json(json!({ "status": "expired" }))).into_response()
}

/// The token is minted here, on the first poll after approval, so it is never stored in plain text.
/// Deleting the code row in the same statement makes the hand-off single use.
pub async fn poll(State(st): State<St>, h: HeaderMap, ext: axum::http::Extensions, Json(r): Json<PollReq>) -> Res<Response> {
    let ip = limits::client_ip(&ext, &h, &st.config.trusted_proxies);
    limits::check(&st, Bucket::DevicePollIp, &limits::ip_key(ip))?;
    if r.poll_token.is_empty() || r.poll_token.len() > 128 {
        return Ok(gone());
    }
    let poll_hash = hash(&r.poll_token);
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let row = tx
        .query_opt(
            "DELETE FROM device_codes WHERE poll_hash = $1 AND approved_at IS NOT NULL AND expires_at > now()
             RETURNING user_id, name, os, client_version",
            &[&poll_hash],
        )
        .await?;
    if let Some(row) = row {
        limits::check(&st, Bucket::DevicePoll, &poll_hash)?;
        let (user_id, name, os, version): (i64, String, String, Option<String>) = (row.get(0), row.get(1), row.get(2), row.get(3));
        let m = mint(&tx, user_id, New { name: &name, os: &os, version: &version, last_hash: r.last_hash.as_deref() }).await?;
        tx.commit().await?;
        return Ok(Json(json!({ "status": "approved", "token": m.token, "username": m.username, "resumed": m.resumed })).into_response());
    }
    let pending = tx.query_opt("SELECT 1 FROM device_codes WHERE poll_hash = $1 AND expires_at > now()", &[&poll_hash]).await?;
    if pending.is_some() {
        limits::check(&st, Bucket::DevicePoll, &poll_hash)?;
    }
    tx.commit().await?;
    Ok(match pending {
        Some(_) => Json(json!({ "status": "pending" })).into_response(),
        None => gone(),
    })
}

#[derive(Deserialize)]
pub struct ExchangeReq {
    code: String,
    verifier: String,
    name: String,
    os: String,
    #[serde(default)]
    last_hash: Option<String>,
}

/// The second half of `/device/connect`: the program that opened it trades the code it got on 127.0.0.1 for a device
/// token, proving with the verifier that it is the one that asked. Each code works once, right or wrong.
pub async fn exchange(State(st): State<St>, h: HeaderMap, ext: axum::http::Extensions, Json(r): Json<ExchangeReq>) -> Res<Json<Value>> {
    let ip = limits::client_ip(&ext, &h, &st.config.trusted_proxies);
    limits::check(&st, Bucket::DeviceStart, &limits::ip_key(ip))?;
    let refused = || err(StatusCode::BAD_REQUEST, "this sign-in expired or was already used, run parallax login again");
    if r.code.is_empty() || r.code.len() > 128 || !pkce::is_verifier(&r.verifier) {
        return Err(refused());
    }
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let row = tx
        .query_opt("DELETE FROM device_grants WHERE code_hash = $1 AND expires_at > now() RETURNING user_id, challenge", &[&hash(&r.code)])
        .await?;
    let Some(row) = row else { return Err(refused()) };
    let (user_id, challenge): (i64, String) = (row.get(0), row.get(1));
    if pkce::challenge(&r.verifier) != challenge {
        tx.commit().await?;
        return Err(refused());
    }
    let (name, os) = name_and_os(&r.name, &r.os);
    let m = mint(&tx, user_id, New { name: &name, os: &os, version: &client_version(&h), last_hash: r.last_hash.as_deref() }).await?;
    tx.commit().await?;
    Ok(Json(json!({ "token": m.token, "username": m.username, "resumed": m.resumed })))
}

/// `parallax logout`: the computer gives up its token. The device and its events stay, and it gets the device back when
/// it signs in again.
pub async fn logout(State(st): State<St>, h: HeaderMap) -> Res<Json<Value>> {
    let d = auth(&st, &h).await?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let gone = tx.query_opt("UPDATE devices SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL RETURNING user_id, name, os", &[&d.id]).await?;
    if let Some(row) = gone {
        let (user_id, name, os): (i64, String, String) = (row.get(0), row.get(1), row.get(2));
        webhooks::queue_for_user(&tx, user_id, "device.retired", json!({ "device": { "name": name, "os": os } })).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn me(State(st): State<St>, h: HeaderMap) -> Res<Json<Value>> {
    let d = auth(&st, &h).await?;
    let c = st.pool.get().await?;
    let r = c
        .query_one(
            "UPDATE devices d SET last_seen_at = now(), client_version = COALESCE($2, d.client_version)
             FROM users u WHERE d.id = $1 AND u.id = d.user_id RETURNING u.username, d.head, d.event_count",
            &[&d.id, &client_version(&h)],
        )
        .await?;
    let (username, head, events): (String, Option<String>, i64) = (r.get(0), r.get(1), r.get(2));
    Ok(Json(json!({ "username": username, "device_id": d.id, "last_hash": head, "events": events })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_from_user_agents() {
        let mut h = HeaderMap::new();
        h.insert(header::USER_AGENT, "parallaxd/0.3.1".parse().unwrap());
        assert_eq!(client_version(&h).as_deref(), Some("0.3.1"));
        h.insert(header::USER_AGENT, "reqwest/0.12".parse().unwrap());
        assert_eq!(client_version(&h), None);
        h.insert(header::USER_AGENT, "parallaxd/<script>".parse().unwrap());
        assert_eq!(client_version(&h), None);
    }
}

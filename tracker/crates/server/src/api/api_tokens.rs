//! Personal read-only API tokens. A person's own scripts read their own data with these, never with a device token.
//! Shown once and stored hashed. Only the read API accepts them, and only for the owner's own data (see `api::read`).

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::app::{reply, signed};
use crate::audit;
use crate::auth::{MaybeSignedIn, Session};
use crate::util::{err, hash, random_token, Res};
use crate::St;

pub const PREFIX: &str = "pat_";
// The prefix plus the first characters of the random part: enough to tell tokens apart in a list.
const SHOWN_LEN: usize = PREFIX.len() + 8;
pub const MAX_ACTIVE: i64 = 10;
const MAX_NAME: usize = 64;
const MAX_EXPIRY_DAYS: i32 = 365;

fn stamp(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// The account a token reads for, or None if the token is unknown, revoked, expired, or its account is banned.
/// Banned accounts lose their editor keys the same way, so a ban stops both kinds of read.
pub async fn user_for_token(st: &St, token: &str) -> Res<Option<i64>> {
    if !token.starts_with(PREFIX) || token.len() > 128 {
        return Ok(None);
    }
    let c = st.pool.get().await?;
    let Some(r) = c
        .query_opt(
            "SELECT t.id, t.user_id FROM api_tokens t JOIN users u ON u.id = t.user_id AND u.trust <> 'banned'
             WHERE t.token_hash = $1 AND t.revoked_at IS NULL AND (t.expires_at IS NULL OR t.expires_at > now())",
            &[&hash(token)],
        )
        .await?
    else {
        return Ok(None);
    };
    let (id, user_id): (i64, i64) = (r.get(0), r.get(1));
    c.execute(
        "UPDATE api_tokens SET last_used_at = now() WHERE id = $1 AND (last_used_at IS NULL OR last_used_at < now() - interval '5 minutes')",
        &[&id],
    )
    .await?;
    Ok(Some(user_id))
}

#[derive(Serialize)]
pub struct Listed {
    id: i64,
    name: String,
    prefix: String,
    created_at: String,
    expires_at: Option<String>,
    expired: bool,
    last_used_at: Option<String>,
}

async fn list_tokens(st: &St, session: Option<Session>) -> Res<Vec<Listed>> {
    let session = signed(session)?;
    let c = st.pool.get().await?;
    let rows = c
        .query(
            "SELECT id, name, prefix, created_at, expires_at, COALESCE(expires_at <= now(), false), last_used_at
             FROM api_tokens WHERE user_id = $1 AND revoked_at IS NULL ORDER BY id",
            &[&session.user.id],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| Listed {
            id: r.get(0),
            name: r.get(1),
            prefix: r.get(2),
            created_at: stamp(r.get(3)),
            expires_at: r.get::<_, Option<DateTime<Utc>>>(4).map(stamp),
            expired: r.get(5),
            last_used_at: r.get::<_, Option<DateTime<Utc>>>(6).map(stamp),
        })
        .collect())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateRequest {
    name: String,
    /// Absent or null: the token never expires.
    #[serde(default)]
    expires_in_days: Option<i32>,
    csrf: String,
}

#[derive(Serialize)]
pub struct Created {
    id: i64,
    name: String,
    prefix: String,
    created_at: String,
    expires_at: Option<String>,
    /// Shown only in this response. Parallax keeps a hash of it and nothing that could show it again.
    token: String,
}

async fn create_token(st: &St, session: Option<Session>, req: CreateRequest) -> Res<Created> {
    let session = signed(session)?;
    session.check_csrf(&req.csrf)?;
    let name = req.name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME || name.chars().any(char::is_control) {
        return Err(err(StatusCode::BAD_REQUEST, "a token name is 1 to 64 characters"));
    }
    if req.expires_in_days.is_some_and(|d| !(1..=MAX_EXPIRY_DAYS).contains(&d)) {
        return Err(err(StatusCode::BAD_REQUEST, "expiry is 1 to 365 days, or none"));
    }
    let token = random_token(PREFIX)?;
    let shown = token[..SHOWN_LEN].to_string();
    let user_id = session.user.id;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Creating and revoking both lock the account row, so two requests cannot both take the last free slot.
    tx.query_one("SELECT id FROM users WHERE id = $1 FOR UPDATE", &[&user_id]).await?;
    let active: i64 = tx
        .query_one(
            "SELECT count(*) FROM api_tokens WHERE user_id = $1 AND revoked_at IS NULL AND (expires_at IS NULL OR expires_at > now())",
            &[&user_id],
        )
        .await?
        .get(0);
    if active >= MAX_ACTIVE {
        return Err(err(StatusCode::CONFLICT, "You already have 10 active API tokens. Revoke one before making another."));
    }
    let row = tx
        .query_one(
            "INSERT INTO api_tokens (user_id, name, token_hash, prefix, expires_at)
             VALUES ($1, $2, $3, $4, CASE WHEN $5::int4 IS NULL THEN NULL ELSE now() + make_interval(days => $5::int4) END)
             RETURNING id, created_at, expires_at",
            &[&user_id, &name, &hash(&token), &shown, &req.expires_in_days],
        )
        .await?;
    let (id, created, expires): (i64, DateTime<Utc>, Option<DateTime<Utc>>) = (row.get(0), row.get(1), row.get(2));
    audit::log(
        &tx,
        Some(user_id),
        "api_token.create",
        Some(user_id),
        json!({ "id": id, "prefix": shown, "name": name, "expires_at": expires.map(stamp), "via": "app" }),
    )
    .await?;
    tx.commit().await?;
    Ok(Created {
        id,
        name: name.to_string(),
        prefix: shown,
        created_at: stamp(created),
        expires_at: expires.map(stamp),
        token,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevokeRequest {
    id: i64,
    csrf: String,
}

#[derive(Serialize)]
pub struct Revoked {
    id: i64,
    revoked: bool,
}

async fn revoke_token(st: &St, session: Option<Session>, req: RevokeRequest) -> Res<Revoked> {
    let session = signed(session)?;
    session.check_csrf(&req.csrf)?;
    let user_id = session.user.id;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    tx.query_one("SELECT id FROM users WHERE id = $1 FOR UPDATE", &[&user_id]).await?;
    // Only the owner's live tokens match, so another person's id looks the same as one that never existed.
    let Some(row) = tx
        .query_opt(
            "SELECT prefix FROM api_tokens WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL FOR UPDATE",
            &[&req.id, &user_id],
        )
        .await?
    else {
        return Err(err(StatusCode::NOT_FOUND, "no such token"));
    };
    let prefix: String = row.get(0);
    tx.execute("UPDATE api_tokens SET revoked_at = now() WHERE id = $1", &[&req.id]).await?;
    audit::log(&tx, Some(user_id), "api_token.revoke", Some(user_id), json!({ "id": req.id, "prefix": prefix, "via": "app" })).await?;
    tx.commit().await?;
    Ok(Revoked { id: req.id, revoked: true })
}

/// `GET /api/app/tokens`: the signed-in person's live tokens. Never the secret.
pub async fn list(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(list_tokens(&st, s).await)
}

/// `POST /api/app/tokens`: body `{ "name", "expires_in_days"?, "csrf" }`. The response carries the secret, once.
pub async fn create(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<CreateRequest>) -> Response {
    reply(create_token(&st, s, req).await)
}

/// `POST /api/app/tokens/revoke`: body `{ "id", "csrf" }`.
pub async fn revoke(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<RevokeRequest>) -> Response {
    reply(revoke_token(&st, s, req).await)
}

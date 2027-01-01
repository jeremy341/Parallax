//! The parts of a connection outside the consent page (`web::connect`): the app's server trades its code for a token
//! and can revoke it, and the person lists and removes apps in Settings. Reading with the token is in `api::read`.

use axum::extract::{Form, FromRequest, Request, State};
use axum::http::{header, Extensions, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use base64::Engine;
use chrono::{DateTime, Utc};
use parallax_core::pkce;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::app::{reply, signed};
use crate::audit;
use crate::auth::{MaybeSignedIn, Session};
use crate::connections::{record_open, stamp, union_scopes, CODE_PREFIX, TOKEN_PREFIX};
use crate::limits::{self, Bucket};
use crate::util::{err, form_decode, hash, random_token, scheme, Res};
use crate::St;

/// OAuth's words, so ordinary libraries understand them.
fn refused(code: StatusCode, error: &str) -> Response {
    (code, Json(json!({ "error": error }))).into_response()
}

/// A form, or the same fields as JSON.
async fn fields<T: DeserializeOwned>(st: &St, req: Request) -> Option<T> {
    let json = req
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/json"));
    if json {
        Json::<T>::from_request(req, st).await.ok().map(|j| j.0)
    } else {
        Form::<T>::from_request(req, st).await.ok().map(|f| f.0)
    }
}

/// Who the app says it is: HTTP Basic, or `client_id` and `client_secret` in the body. `None` if the two disagree.
/// A secret that is sent must be the program's.
async fn client(st: &St, h: &HeaderMap, id: &str, secret: &str) -> Res<Result<(String, bool), Response>> {
    let basic = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| scheme(v, "Basic"))
        .and_then(|v| base64::engine::general_purpose::STANDARD.decode(v.trim()).ok())
        .and_then(|raw| String::from_utf8(raw).ok())
        // RFC 6749 2.3.1: each half is form-encoded before the two are joined.
        .and_then(|s| s.split_once(':').map(|(a, b)| (form_decode(a), form_decode(b))));
    let (id, secret) = match &basic {
        Some((a, b)) if (!id.is_empty() && id != a) || (!secret.is_empty() && secret != b) => {
            return Ok(Err(refused(StatusCode::BAD_REQUEST, "invalid_request")));
        }
        Some((a, b)) => (a.as_str(), b.as_str()),
        None => (id, secret),
    };
    if id.is_empty() || id.len() > 40 {
        return Ok(Err(refused(StatusCode::UNAUTHORIZED, "invalid_client")));
    }
    if secret.is_empty() {
        return Ok(Ok((id.to_string(), false)));
    }
    let stored: Option<String> = st
        .pool
        .get()
        .await?
        .query_opt("SELECT client_secret_hash FROM programs WHERE slug = $1", &[&id])
        .await?
        .and_then(|r| r.get(0));
    if stored != Some(hash(secret)) {
        return Ok(Err(refused(StatusCode::UNAUTHORIZED, "invalid_client")));
    }
    Ok(Ok((id.to_string(), true)))
}

#[derive(Deserialize)]
pub struct TokenForm {
    #[serde(default)]
    grant_type: String,
    #[serde(default)]
    code: String,
    #[serde(default)]
    client_id: String,
    #[serde(default)]
    client_secret: String,
    #[serde(default)]
    redirect_uri: String,
    #[serde(default)]
    code_verifier: String,
}

/// `POST /oauth/token`. A code works once, right or wrong. One that comes back after it was used means
/// somebody else has a copy, so the connection it made is ended.
pub async fn token(State(st): State<St>, h: HeaderMap, ext: Extensions, req: Request) -> Res<Response> {
    limits::check_ip(&st, Bucket::ConnectToken, &ext, &h)?;
    let Some(f) = fields::<TokenForm>(&st, req).await else {
        return Ok(refused(StatusCode::BAD_REQUEST, "invalid_request"));
    };
    if f.grant_type != "authorization_code" {
        return Ok(refused(StatusCode::BAD_REQUEST, "unsupported_grant_type"));
    }
    let (client_id, has_secret) = match client(&st, &h, &f.client_id, &f.client_secret).await? {
        Ok(c) => c,
        Err(refusal) => return Ok(refusal),
    };
    if !has_secret && f.code_verifier.is_empty() {
        return Ok(refused(StatusCode::UNAUTHORIZED, "invalid_client"));
    }
    let bad = || Ok(refused(StatusCode::BAD_REQUEST, "invalid_grant"));
    if !f.code.starts_with(CODE_PREFIX) || f.code.len() > 128 {
        return bad();
    }
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Two codes traded at once take turns here, so only one of their tokens is left.
    tx.query_opt("SELECT 1 FROM users WHERE id = (SELECT user_id FROM app_grants WHERE code_hash = $1) FOR NO KEY UPDATE", &[&hash(&f.code)])
        .await?;
    let Some(r) = tx
        .query_opt(
            "SELECT g.id, g.user_id, p.slug, g.redirect_uri, g.code_challenge, g.token_hash IS NOT NULL,
                    g.revoked_at IS NULL AND g.expires_at > now(), g.code_expires_at > now(),
                    u.trust <> 'banned' AND g.redirect_uri = ANY(p.redirect_uris), g.scopes, g.program_id, g.review_terms
             FROM app_grants g JOIN programs p ON p.id = g.program_id JOIN users u ON u.id = g.user_id
             WHERE g.code_hash = $1 FOR UPDATE OF g",
            &[&hash(&f.code)],
        )
        .await?
    else {
        return bad();
    };
    let (id, user_id, slug): (i64, i64, String) = (r.get(0), r.get(1), r.get(2));
    let (redirect_uri, challenge): (String, Option<String>) = (r.get(3), r.get(4));
    let (used, live, fresh, allowed): (bool, bool, bool, bool) = (r.get(5), r.get(6), r.get(7), r.get(8));
    let scopes: Vec<String> = r.get(9);
    // Asked with a challenge, the verifier must match. Without one only the secret proves the app.
    let proof = match &challenge {
        Some(challenge) => pkce::is_verifier(&f.code_verifier) && pkce::challenge(&f.code_verifier) == *challenge,
        None => has_secret,
    };
    let proven = proof && client_id == slug && f.redirect_uri == redirect_uri;
    if !live || !allowed {
        return bad();
    }
    if used || !proven {
        // A wrong guess at a used code changes nothing: the holder of the real verifier keeps their connection.
        if !used || proven {
            tx.execute("UPDATE app_grants SET revoked_at = now() WHERE id = $1", &[&id]).await?;
            let action = if used { "app.replay" } else { "app.refused" };
            audit::log(&tx, None, action, Some(user_id), json!({ "program": slug })).await?;
            tx.commit().await?;
        }
        return bad();
    }
    if !fresh {
        return bad();
    }
    // The connection before ends now, and what it allowed is kept.
    let program_id: i64 = r.get(10);
    let before = tx
        .query(
            "UPDATE app_grants SET revoked_at = now()
             WHERE user_id = $1 AND program_id = $2 AND revoked_at IS NULL AND token_hash IS NOT NULL
             RETURNING scopes, expires_at > now(), review_terms",
            &[&user_id, &program_id],
        )
        .await?;
    let kept: Vec<String> = before.iter().filter(|r| r.get(1)).flat_map(|r| r.get::<_, Vec<String>>(0)).collect();
    let scopes = union_scopes(&scopes.iter().map(String::as_str).collect::<Vec<_>>(), &kept);
    // An approval of the record is never taken away by connecting again for something else.
    let terms = before
        .iter()
        .filter(|r| r.get(1) && r.get::<_, Vec<String>>(0).iter().any(|s| s == "review"))
        .map(|r| r.get::<_, i32>(2))
        .fold(r.get::<_, i32>(11), i32::max);
    let token = random_token(TOKEN_PREFIX)?;
    let created: DateTime<Utc> = tx
        .query_one(
            "UPDATE app_grants SET token_hash = $2, scopes = $3, review_terms = $4 WHERE id = $1 RETURNING created_at",
            &[&id, &hash(&token), &scopes, &terms],
        )
        .await?
        .get(0);
    audit::log(&tx, None, "app.token", Some(user_id), json!({ "program": slug })).await?;
    tx.commit().await?;
    // No `expires_in`: reading renews the token, and a library told a date would drop a token that still works.
    Ok(Json(json!({ "access_token": token, "token_type": "Bearer", "scope": scopes.join(" "), "created_at": created.timestamp() }))
        .into_response())
}

#[derive(Deserialize)]
pub struct RevokeForm {
    #[serde(default)]
    token: String,
    #[serde(default)]
    client_id: String,
    #[serde(default)]
    client_secret: String,
}

/// `POST /oauth/revoke`: an app gives up its own access. As RFC 7009 has it, the answer is the same whether or not the
/// token meant anything.
pub async fn revoke(State(st): State<St>, h: HeaderMap, ext: Extensions, req: Request) -> Res<Response> {
    limits::check_ip(&st, Bucket::ConnectToken, &ext, &h)?;
    let Some(f) = fields::<RevokeForm>(&st, req).await else {
        return Ok(refused(StatusCode::BAD_REQUEST, "invalid_request"));
    };
    let client_id = match client(&st, &h, &f.client_id, &f.client_secret).await? {
        Ok((id, _)) => id,
        Err(refusal) => return Ok(refusal),
    };
    if f.token.starts_with(TOKEN_PREFIX) && f.token.len() <= 128 {
        let mut c = st.pool.get().await?;
        let tx = c.transaction().await?;
        if let Some(r) = tx
            .query_opt(
                "UPDATE app_grants g SET revoked_at = now() FROM programs p
                 WHERE p.id = g.program_id AND g.token_hash = $1 AND p.slug = $2 AND g.revoked_at IS NULL
                 RETURNING g.user_id, g.program_id",
                &[&hash(&f.token), &client_id],
            )
            .await?
        {
            end_all(&tx, r.get(0), r.get(1)).await?;
            audit::log(&tx, None, "app.disconnect_app", Some(r.get(0)), json!({ "program": client_id })).await?;
        }
        tx.commit().await?;
    }
    Ok(Json(json!({})).into_response())
}

/// Ends what a person still has with a program, codes not traded yet included.
async fn end_all(tx: &tokio_postgres::Transaction<'_>, user_id: i64, program_id: i64) -> Res<u64> {
    Ok(tx
        .execute("UPDATE app_grants SET revoked_at = now() WHERE user_id = $1 AND program_id = $2 AND revoked_at IS NULL", &[&user_id, &program_id])
        .await?)
}

#[derive(Serialize)]
pub struct Connected {
    id: i64,
    app: String,
    /// The site the app sends people back to: where the hours go.
    host: String,
    scopes: Vec<String>,
    /// Whether the program can read the person's record for review.
    record_open: bool,
    verified: bool,
    connected_at: String,
    expires_at: String,
    last_read_at: Option<String>,
}

async fn list_apps(st: &St, session: Option<Session>) -> Res<Vec<Connected>> {
    let session = signed(session)?;
    let c = st.pool.get().await?;
    let rows = c
        // One row an app: the connection, or else the newest code still waiting to be traded.
        .query(
            "SELECT * FROM (
                 SELECT DISTINCT ON (g.program_id) g.id, p.name, g.redirect_uri, g.created_at, g.expires_at, g.last_read_at,
                        g.scopes, p.verified, g.review_terms
                 FROM app_grants g JOIN programs p ON p.id = g.program_id
                 WHERE g.user_id = $1 AND g.revoked_at IS NULL AND g.expires_at > now()
                   AND (g.token_hash IS NOT NULL OR g.code_expires_at > now())
                 ORDER BY g.program_id, g.token_hash IS NULL, g.id DESC
             ) one ORDER BY id DESC",
            &[&session.user.id],
        )
        .await?;
    let mut apps = Vec::with_capacity(rows.len());
    for r in &rows {
        apps.push(Connected {
            record_open: record_open(&r.get::<_, Vec<String>>(6), r.get(8)),
            id: r.get(0),
            app: r.get(1),
            host: host_of(r.get(2)),
            scopes: r.get(6),
            verified: r.get(7),
            connected_at: stamp(r.get(3)),
            expires_at: stamp(r.get(4)),
            last_read_at: r.get::<_, Option<DateTime<Utc>>>(5).map(stamp),
        });
    }
    Ok(apps)
}

/// Registered addresses are checked URLs with a host, so this always finds one.
pub fn host_of(address: &str) -> String {
    reqwest::Url::parse(address).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default()
}

/// `GET /api/app/apps`: the apps connected to the signed-in person now.
pub async fn list(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(list_apps(&st, s).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisconnectRequest {
    id: i64,
    csrf: String,
}

async fn disconnect_app(st: &St, session: Option<Session>, req: DisconnectRequest) -> Res<Value> {
    let session = signed(session)?;
    session.check_csrf(&req.csrf)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Only the owner's connections match, so another person's id looks the same as one that never existed. One that a
    // new code has replaced since the page was read still names its app.
    let found = tx
        .query_opt(
            "SELECT p.id, p.slug FROM app_grants g JOIN programs p ON p.id = g.program_id WHERE g.id = $1 AND g.user_id = $2",
            &[&req.id, &session.user.id],
        )
        .await?;
    let missing = || err(StatusCode::NOT_FOUND, "no such app");
    let r = found.ok_or_else(missing)?;
    if end_all(&tx, session.user.id, r.get(0)).await? == 0 {
        return Err(missing());
    }
    let slug: String = r.get(1);
    audit::log(&tx, Some(session.user.id), "app.disconnect", Some(session.user.id), json!({ "program": slug })).await?;
    tx.commit().await?;
    Ok(json!({ "id": req.id, "disconnected": true }))
}

/// `POST /api/app/apps/disconnect`: body `{ "id", "csrf" }`. Takes effect on the app's next request.
pub async fn disconnect(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<DisconnectRequest>) -> Response {
    reply(disconnect_app(&st, s, req).await)
}

//! The parts of a connection outside the consent page (`web::connect`): the app's server trades its code for a token,
//! asks about it and can revoke it, and the person lists and removes apps in Settings. Reading with the token is in
//! `api::read`. The OAuth routes answer as Hackatime's do (Doorkeeper).

use std::collections::HashMap;

use axum::extract::{Form, FromRequest, Query, Request, State};
use axum::http::{header, Extensions, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use base64::Engine;
use chrono::{DateTime, Utc};
use parallax_core::pkce;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::app::{reply, signed};
use crate::audit;
use crate::auth::{MaybeSignedIn, Session};
use crate::connections::{
    self, record_open, stamp, union_scopes, CODE_PREFIX, HAS_TOKEN, MAX_OLDER_TOKENS, TOKEN_PREFIX, TOKEN_SECS,
};
use crate::limits::{self, Bucket};
use crate::util::{bearer, err, form_decode, hash, random_token, scheme, Res};
use crate::St;

const BAD_CLIENT: &str = "Client authentication failed due to unknown client, no client authentication included, or \
    unsupported authentication method.";
const BAD_GRANT: &str = "The provided authorization grant is invalid, expired, revoked, does not match the redirection \
    URI used in the authorization request, or was issued to another client.";
const BAD_GRANT_TYPE: &str = "The authorization grant type is not supported by the authorization server.";
const TWO_CLIENTS: &str = "The request utilizes more than one mechanism for authenticating the client.";
const BAD_TOKEN: &str = "The access token is invalid";
const NOT_AUTHORIZED: &str =
    "Request need to be authorized. Required parameter for authorizing request is missing or invalid.";

/// OAuth's words, so ordinary libraries understand them: the body, status and header Doorkeeper sends.
fn refused(code: StatusCode, error: &str, description: &str) -> Response {
    let mut body = json!({ "error": error, "error_description": description });
    if error == "invalid_token" {
        body["state"] = json!("unauthorized");
    }
    let challenge = format!("Bearer realm=\"Doorkeeper\", error=\"{error}\", error_description=\"{description}\"");
    (code, [(header::WWW_AUTHENTICATE, challenge)], Json(body)).into_response()
}

fn invalid_client() -> Response {
    refused(StatusCode::UNAUTHORIZED, "invalid_client", BAD_CLIENT)
}

fn invalid_grant() -> Response {
    refused(StatusCode::BAD_REQUEST, "invalid_grant", BAD_GRANT)
}

fn invalid_token() -> Response {
    refused(StatusCode::UNAUTHORIZED, "invalid_token", BAD_TOKEN)
}

fn missing(param: &str) -> Response {
    refused(StatusCode::BAD_REQUEST, "invalid_request", &format!("Missing required parameter: {param}."))
}

type Params = HashMap<String, String>;

/// The parameters as Rails reads them: a form or JSON body, and the address's query, which wins. A body that can't be
/// read has none.
async fn fields(st: &St, req: Request) -> Params {
    let query = Query::<Params>::try_from_uri(req.uri()).map(|q| q.0).unwrap_or_default();
    let json = req
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/json"));
    let mut all: Params = if json {
        let body = Json::<HashMap<String, Value>>::from_request(req, st).await.map(|j| j.0).unwrap_or_default();
        body.into_iter().filter_map(|(k, v)| Some((k, v.as_str()?.to_string()))).collect()
    } else {
        Form::<Params>::from_request(req, st).await.map(|f| f.0).unwrap_or_default()
    };
    all.extend(query);
    all
}

fn field<'a>(f: &'a Params, name: &str) -> &'a str {
    f.get(name).map_or("", String::as_str)
}

/// Who the app says it is: HTTP Basic, or `client_id` and `client_secret` among the parameters. `None` if the two
/// disagree.
fn credentials(h: &HeaderMap, f: &Params) -> Option<(String, String)> {
    let (id, secret) = (field(f, "client_id"), field(f, "client_secret"));
    let basic = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| scheme(v, "Basic"))
        .and_then(|v| base64::engine::general_purpose::STANDARD.decode(v.trim()).ok())
        .and_then(|raw| String::from_utf8(raw).ok())
        // RFC 6749 2.3.1: each half is form-encoded before the two are joined.
        .and_then(|s| s.split_once(':').map(|(a, b)| (form_decode(a), form_decode(b))));
    match basic {
        Some((a, b)) if (!id.is_empty() && id != a) || (!secret.is_empty() && secret != b) => None,
        Some(pair) => Some(pair),
        None => Some((id.to_string(), secret.to_string())),
    }
}

/// Whether this is a program, and if so whether it proved it with its secret. A secret that is sent must be right.
async fn program_client(st: &St, id: &str, secret: &str) -> Res<Option<bool>> {
    if id.is_empty() || id.len() > 40 {
        return Ok(None);
    }
    let c = st.pool.get().await?;
    let Some(r) = c.query_opt("SELECT client_secret_hash FROM programs WHERE slug = $1", &[&id]).await? else {
        return Ok(None);
    };
    if secret.is_empty() {
        return Ok(Some(false));
    }
    Ok((r.get::<_, Option<String>>(0) == Some(hash(secret))).then_some(true))
}

/// `POST /oauth/token`. A code works once, right or wrong. One that comes back after it was used means
/// somebody else has a copy, so the connection it made is ended.
pub async fn token(State(st): State<St>, h: HeaderMap, ext: Extensions, req: Request) -> Res<Response> {
    limits::check_ip(&st, Bucket::ConnectToken, &ext, &h)?;
    let f = fields(&st, req).await;
    match field(&f, "grant_type") {
        "authorization_code" => {}
        "" => return Ok(missing("grant_type")),
        _ => return Ok(refused(StatusCode::BAD_REQUEST, "unsupported_grant_type", BAD_GRANT_TYPE)),
    }
    let Some((client_id, secret)) = credentials(&h, &f) else {
        return Ok(refused(StatusCode::BAD_REQUEST, "invalid_request", TWO_CLIENTS));
    };
    let (code, sent_back_to, verifier) = (field(&f, "code"), field(&f, "redirect_uri"), field(&f, "code_verifier"));
    if code.is_empty() {
        return Ok(missing("code"));
    }
    if sent_back_to.is_empty() {
        return Ok(missing("redirect_uri"));
    }
    let Some(has_secret) = program_client(&st, &client_id, &secret).await? else {
        return Ok(invalid_client());
    };
    if !has_secret && verifier.is_empty() {
        return Ok(invalid_client());
    }
    let bad = || Ok(invalid_grant());
    if !code.starts_with(CODE_PREFIX) || code.len() > 128 {
        return bad();
    }
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Two codes traded at once take turns here, so only one of their grants is left.
    tx.query_opt("SELECT 1 FROM users WHERE id = (SELECT user_id FROM app_grants WHERE code_hash = $1) FOR NO KEY UPDATE", &[&hash(code)])
        .await?;
    let Some(r) = tx
        .query_opt(
            "SELECT g.id, g.user_id, p.slug, g.redirect_uri, g.code_challenge, g.token_hash IS NOT NULL,
                    g.revoked_at IS NULL AND g.expires_at > now(), g.code_expires_at > now(),
                    u.trust <> 'banned' AND g.redirect_uri = ANY(p.redirect_uris), g.scopes, g.program_id, g.review_terms
             FROM app_grants g JOIN programs p ON p.id = g.program_id JOIN users u ON u.id = g.user_id
             WHERE g.code_hash = $1 FOR UPDATE OF g",
            &[&hash(code)],
        )
        .await?
    else {
        return bad();
    };
    let (id, user_id, slug): (i64, i64, String) = (r.get(0), r.get(1), r.get(2));
    let (redirect_uri, challenge): (String, Option<String>) = (r.get(3), r.get(4));
    let (used, live, fresh, allowed): (bool, bool, bool, bool) = (r.get(5), r.get(6), r.get(7), r.get(8));
    let scopes: Vec<String> = r.get(9);
    if challenge.is_some() && verifier.is_empty() {
        return Ok(missing("code_verifier"));
    }
    // Asked with a challenge, the verifier must match. Without one only the secret proves the app.
    let proof = match &challenge {
        Some(challenge) => pkce::is_verifier(verifier) && pkce::challenge(verifier) == *challenge,
        None => has_secret,
    };
    let proven = proof && client_id == slug && sent_back_to == redirect_uri;
    if used && proven {
        // A later sign-in may have carried this code's token on, so that grant ends too.
        let ended = tx
            .execute(
                "UPDATE app_grants SET revoked_at = now() WHERE revoked_at IS NULL
                 AND (id = $1 OR older_token_hashes @> ARRAY[(SELECT token_hash FROM app_grants WHERE id = $1)])",
                &[&id],
            )
            .await?;
        if ended > 0 {
            audit::log(&tx, None, "app.replay", Some(user_id), json!({ "program": slug })).await?;
            tx.commit().await?;
        }
        return bad();
    }
    if !live || !allowed {
        return bad();
    }
    if !proven {
        // A wrong guess at a used code changes nothing: the holder of the real verifier keeps their connection.
        if !used {
            tx.execute("UPDATE app_grants SET revoked_at = now() WHERE id = $1", &[&id]).await?;
            audit::log(&tx, None, "app.refused", Some(user_id), json!({ "program": slug })).await?;
            tx.commit().await?;
        }
        return bad();
    }
    if !fresh {
        return bad();
    }
    // The grant before ends now. What it allowed is kept, and its tokens if it was made for this address.
    let program_id: i64 = r.get(10);
    let before = tx
        .query(
            "UPDATE app_grants SET revoked_at = now()
             WHERE user_id = $1 AND program_id = $2 AND revoked_at IS NULL AND token_hash IS NOT NULL
             RETURNING scopes, expires_at > now(), review_terms, redirect_uri, token_hash, older_token_hashes",
            &[&user_id, &program_id],
        )
        .await?;
    let older: Vec<String> = before
        .iter()
        .filter(|r| r.get(1) && r.get::<_, String>(3) == redirect_uri)
        .flat_map(|r| std::iter::once(r.get(4)).chain(r.get::<_, Vec<String>>(5)))
        .take(MAX_OLDER_TOKENS)
        .collect();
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
            "UPDATE app_grants SET token_hash = $2, scopes = $3, review_terms = $4, older_token_hashes = $5
             WHERE id = $1 RETURNING created_at",
            &[&id, &hash(&token), &scopes, &terms, &older],
        )
        .await?
        .get(0);
    audit::log(&tx, None, "app.token", Some(user_id), json!({ "program": slug })).await?;
    tx.commit().await?;
    // `expires_in` is Hackatime's; a connection left unused for `ACCESS_DAYS` still ends before that.
    Ok(Json(json!({ "access_token": token, "token_type": "Bearer", "expires_in": TOKEN_SECS, "scope": scopes.join(" "),
        "created_at": created.timestamp() }))
    .into_response())
}

/// `POST /oauth/revoke`: an app gives up its own access, every token of it at once. A token that means nothing gets
/// the same answer; another app's is refused.
pub async fn revoke(State(st): State<St>, h: HeaderMap, ext: Extensions, req: Request) -> Res<Response> {
    limits::check_ip(&st, Bucket::ConnectToken, &ext, &h)?;
    let f = fields(&st, req).await;
    let Some((client_id, secret)) = credentials(&h, &f) else {
        return Ok(refused(StatusCode::BAD_REQUEST, "invalid_request", TWO_CLIENTS));
    };
    let token = field(&f, "token");
    let done = || Ok(Json(json!({})).into_response());
    if !token.starts_with(TOKEN_PREFIX) || token.len() > 128 {
        return done();
    }
    let known = program_client(&st, &client_id, &secret).await?.is_some();
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let Some(r) = tx
        .query_opt(
            &format!(
                "SELECT g.user_id, g.program_id, p.slug FROM app_grants g JOIN programs p ON p.id = g.program_id
                 WHERE {HAS_TOKEN} AND g.revoked_at IS NULL"
            ),
            &[&hash(token)],
        )
        .await?
    else {
        return done();
    };
    if !known || r.get::<_, String>(2) != client_id {
        let body = json!({ "error": "unauthorized_client", "error_description": "You are not authorized to revoke this token" });
        return Ok((StatusCode::FORBIDDEN, Json(body)).into_response());
    }
    if end_all(&tx, r.get(0), r.get(1)).await? > 0 {
        audit::log(&tx, None, "app.disconnect_app", Some(r.get(0)), json!({ "program": client_id })).await?;
    }
    tx.commit().await?;
    done()
}

/// A working token and when it was made. An earlier one keeps its own date.
async fn working(st: &St, token: &str) -> Res<Option<(connections::Token, DateTime<Utc>)>> {
    let c = st.pool.get().await?;
    let Some(found) = connections::by_token(&c, token).await? else {
        return Ok(None);
    };
    let created = c.query_one("SELECT created_at FROM app_grants WHERE token_hash = $1", &[&hash(token)]).await?.get(0);
    Ok(Some((found, created)))
}

/// `GET /oauth/token/info`: what the token in the `Authorization` header is. It counts as a read.
pub async fn token_info(State(st): State<St>, h: HeaderMap, ext: Extensions) -> Res<Response> {
    limits::check_ip(&st, Bucket::ApiLookup, &ext, &h)?;
    let Some((t, created)) = working(&st, &bearer(&h).unwrap_or_default()).await? else {
        return Ok(invalid_token());
    };
    limits::check(&st, Bucket::ConnectRead, &t.allowed.grant.to_string())?;
    connections::note_read(&st.pool, t.allowed.grant, t.user_id, &t.slug).await?;
    let left = (created.timestamp() + TOKEN_SECS - Utc::now().timestamp()).max(0);
    Ok(Json(json!({ "resource_owner_id": t.user_id, "scope": t.allowed.scopes, "expires_in": left,
        "application": { "uid": t.slug }, "created_at": created.timestamp() }))
    .into_response())
}

/// `POST /oauth/introspect` (RFC 7662): a program asks about a token of its own, with its secret or with another of its
/// tokens. It learns nothing of anybody else's.
pub async fn introspect(State(st): State<St>, h: HeaderMap, ext: Extensions, req: Request) -> Res<Response> {
    limits::check_ip(&st, Bucket::ApiLookup, &ext, &h)?;
    let own = bearer(&h);
    let f = fields(&st, req).await;
    let Some((client_id, secret)) = credentials(&h, &f) else {
        return Ok(refused(StatusCode::BAD_REQUEST, "invalid_request", TWO_CLIENTS));
    };
    let token = field(&f, "token");
    let slug = if !client_id.is_empty() {
        if program_client(&st, &client_id, &secret).await? != Some(true) {
            return Ok(invalid_client());
        }
        client_id
    } else if let Some(own) = own.filter(|t| !t.is_empty()) {
        let Some((asking, _)) = working(&st, &own).await? else {
            return Ok(invalid_token());
        };
        let theirs: Option<String> = st
            .pool
            .get()
            .await?
            .query_opt(
                "SELECT p.slug FROM app_grants g JOIN programs p ON p.id = g.program_id WHERE g.token_hash = $1",
                &[&hash(token)],
            )
            .await?
            .map(|r| r.get(0));
        if own == token || theirs.as_ref() != Some(&asking.slug) {
            return Ok(invalid_token());
        }
        asking.slug
    } else {
        return Ok(refused(StatusCode::BAD_REQUEST, "invalid_request", NOT_AUTHORIZED));
    };
    let body = match working(&st, token).await?.filter(|(t, _)| t.slug == slug) {
        Some((t, created)) => json!({ "active": true, "scope": t.allowed.scopes.join(" "), "client_id": t.slug,
            "token_type": "Bearer", "iat": created.timestamp(), "exp": created.timestamp() + TOKEN_SECS }),
        None => json!({ "active": false }),
    };
    Ok(Json(body).into_response())
}

/// Ends what a person still has with a program, codes not traded yet included.
async fn end_all(tx: &tokio_postgres::Transaction<'_>, user_id: i64, program_id: i64) -> Res<u64> {
    // Takes turns with a code being made or traded, so none of either slips past.
    tx.query_opt("SELECT 1 FROM users WHERE id = $1 FOR NO KEY UPDATE", &[&user_id]).await?;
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
            record_open: r.get(7) && record_open(&r.get::<_, Vec<String>>(6), r.get(8)),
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

//! The two halves of a connection outside the consent page (`web::connect`): the app's server trades its code for a
//! token, reads hours with it and can revoke it, and the person lists and removes apps in Settings. See `connections`.

use axum::extract::{Form, State};
use axum::http::{Extensions, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Utc};
use parallax_core::pkce;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::app::{reply, signed};
use crate::audit;
use crate::auth::{MaybeSignedIn, Session};
use crate::connections::{stamp, ACCESS_DAYS, CODE_PREFIX, TOKEN_PREFIX};
use crate::limits::{self, Bucket};
use crate::util::{bearer, err, hash, random_token, Res};
use crate::St;

/// OAuth's words, so ordinary libraries understand them.
fn refused(code: StatusCode, error: &str) -> Response {
    (code, Json(json!({ "error": error }))).into_response()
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
    redirect_uri: String,
    #[serde(default)]
    code_verifier: String,
}

/// `POST /oauth/token`. A code works once, right or wrong. One that comes back after it was used means
/// somebody else has a copy, so the connection it made is ended.
pub async fn token(State(st): State<St>, h: HeaderMap, ext: Extensions, Form(f): Form<TokenForm>) -> Res<Response> {
    limits::check_ip(&st, Bucket::ConnectToken, &ext, &h)?;
    if f.grant_type != "authorization_code" {
        return Ok(refused(StatusCode::BAD_REQUEST, "unsupported_grant_type"));
    }
    let bad = || Ok(refused(StatusCode::BAD_REQUEST, "invalid_grant"));
    if !f.code.starts_with(CODE_PREFIX) || f.code.len() > 128 || !pkce::is_verifier(&f.code_verifier) {
        return bad();
    }
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let Some(r) = tx
        .query_opt(
            "SELECT g.id, g.user_id, p.slug, g.redirect_uri, g.code_challenge, g.token_hash IS NOT NULL,
                    g.revoked_at IS NULL AND g.expires_at > now(), g.code_expires_at > now(),
                    u.trust <> 'banned' AND g.redirect_uri = ANY(p.redirect_uris)
             FROM app_grants g JOIN programs p ON p.id = g.program_id JOIN users u ON u.id = g.user_id
             WHERE g.code_hash = $1 FOR UPDATE OF g",
            &[&hash(&f.code)],
        )
        .await?
    else {
        return bad();
    };
    let (id, user_id, slug): (i64, i64, String) = (r.get(0), r.get(1), r.get(2));
    let (redirect_uri, challenge): (String, String) = (r.get(3), r.get(4));
    let (used, live, fresh, allowed): (bool, bool, bool, bool) = (r.get(5), r.get(6), r.get(7), r.get(8));
    let proven = pkce::challenge(&f.code_verifier) == challenge && f.client_id == slug && f.redirect_uri == redirect_uri;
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
    let token = random_token(TOKEN_PREFIX)?;
    tx.execute("UPDATE app_grants SET token_hash = $2 WHERE id = $1", &[&id, &hash(&token)]).await?;
    audit::log(&tx, None, "app.token", Some(user_id), json!({ "program": slug })).await?;
    tx.commit().await?;
    // No `expires_in`: reading renews the token, and a library told a date would drop a token that still works.
    Ok(Json(json!({ "access_token": token, "token_type": "Bearer", "scope": "read" })).into_response())
}

struct Grant {
    id: i64,
    user_id: i64,
    slug: String,
    username: String,
}

/// The live connection a token belongs to. Removed, run out, a banned account and an address staff took away all end it
/// on the next request.
async fn grant_for(st: &St, h: &HeaderMap, ext: &Extensions) -> Res<Option<Grant>> {
    let token = bearer(h).filter(|t| t.starts_with(TOKEN_PREFIX) && t.len() <= 128);
    let row = match token {
        Some(token) => {
            st.pool
                .get()
                .await?
                .query_opt(
                    "SELECT g.id, g.user_id, p.slug, u.username
                     FROM app_grants g JOIN programs p ON p.id = g.program_id JOIN users u ON u.id = g.user_id
                     WHERE g.token_hash = $1 AND g.revoked_at IS NULL AND g.expires_at > now()
                       AND u.trust <> 'banned' AND g.redirect_uri = ANY(p.redirect_uris)",
                    &[&hash(&token)],
                )
                .await?
        }
        None => None,
    };
    let Some(r) = row else {
        limits::check_ip(st, Bucket::FailedAuth, ext, h)?;
        return Ok(None);
    };
    Ok(Some(Grant { id: r.get(0), user_id: r.get(1), slug: r.get(2), username: r.get(3) }))
}

/// Records the read, which also renews the connection, and writes it to the activity log at most once an hour.
async fn note_read(st: &St, g: &Grant) -> Res<()> {
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // The row lock also keeps two reads at once from both writing the hourly line.
    tx.execute(
        "UPDATE app_grants SET last_read_at = now(), expires_at = now() + make_interval(days => $2) WHERE id = $1",
        &[&g.id, &ACCESS_DAYS],
    )
    .await?;
    let detail = json!({ "program": g.slug, "grant": g.id });
    tx.execute(
        "INSERT INTO audit_log (actor_id, action, target_user_id, detail)
         SELECT NULL::bigint, 'app.read', $1::bigint, $2::jsonb
         WHERE NOT EXISTS (
             SELECT 1 FROM audit_log WHERE action = 'app.read' AND target_user_id = $1::bigint
               AND at > now() - interval '1 hour' AND detail->>'grant' = $3)",
        &[&g.user_id, &detail, &g.id.to_string()],
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// `GET /api/v1/authenticated/hours`: who the person is, their counted time, and that time by project. A hidden project's
/// time is in the total and its name is not listed, as on a public profile. Agent runtime is left out.
pub async fn hours(State(st): State<St>, h: HeaderMap, ext: Extensions) -> Res<Response> {
    let Some(g) = grant_for(&st, &h, &ext).await? else {
        return Ok(refused(StatusCode::UNAUTHORIZED, "invalid_token"));
    };
    limits::check(&st, Bucket::ConnectRead, &g.id.to_string())?;
    let rows = st
        .pool
        .get()
        .await?
        .query(
            "SELECT d.project, sum(d.seconds)::float8, COALESCE(bool_or(p.hidden), FALSE)
             FROM user_days d LEFT JOIN projects p ON p.user_id = d.user_id AND p.id = d.project
             WHERE d.user_id = $1 AND d.class <> 'agent' GROUP BY d.project ORDER BY d.project",
            &[&g.user_id],
        )
        .await?;
    let mut total = 0;
    let mut projects = Vec::new();
    for r in &rows {
        let (name, seconds, hidden): (String, i64, bool) = (r.get(0), r.get::<_, f64>(1).round() as i64, r.get(2));
        total += seconds;
        if !name.is_empty() && !hidden {
            projects.push(json!({ "name": name, "total_seconds": seconds }));
        }
    }
    note_read(&st, &g).await?;
    Ok(Json(json!({ "id": g.user_id, "username": g.username, "total_seconds": total, "projects": projects })).into_response())
}

#[derive(Deserialize)]
pub struct RevokeForm {
    #[serde(default)]
    token: String,
    #[serde(default)]
    client_id: String,
}

/// `POST /oauth/revoke`: an app gives up its own access. As RFC 7009 has it, the answer is the same whether or not the
/// token meant anything.
pub async fn revoke(State(st): State<St>, h: HeaderMap, ext: Extensions, Form(f): Form<RevokeForm>) -> Res<Response> {
    limits::check_ip(&st, Bucket::ConnectToken, &ext, &h)?;
    if f.token.starts_with(TOKEN_PREFIX) && f.token.len() <= 128 {
        let mut c = st.pool.get().await?;
        let tx = c.transaction().await?;
        if let Some(r) = tx
            .query_opt(
                "UPDATE app_grants g SET revoked_at = now() FROM programs p
                 WHERE p.id = g.program_id AND g.token_hash = $1 AND p.slug = $2 AND g.revoked_at IS NULL
                 RETURNING g.user_id",
                &[&hash(&f.token), &f.client_id],
            )
            .await?
        {
            audit::log(&tx, None, "app.disconnect_app", Some(r.get(0)), json!({ "program": f.client_id })).await?;
        }
        tx.commit().await?;
    }
    Ok(Json(json!({})).into_response())
}

#[derive(Serialize)]
pub struct Connected {
    id: i64,
    app: String,
    /// The site the app sends people back to: where the hours go.
    host: String,
    connected_at: String,
    expires_at: String,
    last_read_at: Option<String>,
}

async fn list_apps(st: &St, session: Option<Session>) -> Res<Vec<Connected>> {
    let session = signed(session)?;
    let rows = st
        .pool
        .get()
        .await?
        .query(
            "SELECT g.id, p.name, g.redirect_uri, g.created_at, g.expires_at, g.last_read_at
             FROM app_grants g JOIN programs p ON p.id = g.program_id
             WHERE g.user_id = $1 AND g.revoked_at IS NULL AND g.expires_at > now()
               AND (g.token_hash IS NOT NULL OR g.code_expires_at > now())
             ORDER BY g.id DESC",
            &[&session.user.id],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| Connected {
            id: r.get(0),
            app: r.get(1),
            host: host_of(r.get(2)),
            connected_at: stamp(r.get(3)),
            expires_at: stamp(r.get(4)),
            last_read_at: r.get::<_, Option<DateTime<Utc>>>(5).map(stamp),
        })
        .collect())
}

/// Registered addresses are checked https URLs with a domain name, so this always finds one.
pub fn host_of(address: &str) -> String {
    reqwest::Url::parse(address).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default()
}

/// `GET /api/app/apps`: the apps that can read the signed-in person's hours now.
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
    // Only the owner's live connections match, so another person's id looks the same as one that never existed.
    let Some(r) = tx
        .query_opt(
            "UPDATE app_grants g SET revoked_at = now() FROM programs p
             WHERE p.id = g.program_id AND g.id = $1 AND g.user_id = $2 AND g.revoked_at IS NULL RETURNING p.slug",
            &[&req.id, &session.user.id],
        )
        .await?
    else {
        return Err(err(StatusCode::NOT_FOUND, "no such app"));
    };
    let slug: String = r.get(0);
    audit::log(&tx, Some(session.user.id), "app.disconnect", Some(session.user.id), json!({ "program": slug })).await?;
    tx.commit().await?;
    Ok(json!({ "id": req.id, "disconnected": true }))
}

/// `POST /api/app/apps/disconnect`: body `{ "id", "csrf" }`. Takes effect on the app's next request.
pub async fn disconnect(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<DisconnectRequest>) -> Response {
    reply(disconnect_app(&st, s, req).await)
}

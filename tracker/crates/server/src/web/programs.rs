//! What a program's owner manages from the dashboard: the keys, return addresses, client secret and submit link. Only the
//! program's leads get in; to anyone else it does not exist.

use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use deadpool_postgres::GenericClient;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::app::{reply, signed};
use crate::auth::{MaybeSignedIn, Session};
use crate::submissions::{body, not_found, refuse};
use crate::util::{err, refused_or_internal, Res};
use crate::{connections, programs, St};

const LIVE_KEYS: i64 = 20;

type Form = Result<Json<Value>, JsonRejection>;

/// The signed-in person as a lead of one program.
struct Member {
    session: Session,
    program: i64,
    slug: String,
    name: String,
}

impl Member {
    fn id(&self) -> i64 {
        self.session.user.id
    }
}

/// Anyone who is not a lead of it, or is banned, gets what a program that does not exist gets.
async fn lead(st: &St, session: Option<Session>, slug: &str) -> Res<Member> {
    let session = signed(session)?;
    let r = st
        .pool
        .get()
        .await?
        .query_opt(
            "SELECT p.id, p.slug, p.name FROM programs p
             JOIN program_members m ON m.program_id = p.id JOIN users u ON u.id = m.user_id
             WHERE p.slug = $1 AND m.user_id = $2 AND m.role = 'lead' AND u.trust <> 'banned'",
            &[&slug, &session.user.id],
        )
        .await?
        .ok_or_else(not_found)?;
    Ok(Member { session, program: r.get(0), slug: r.get(1), name: r.get(2) })
}

/// A lead's write: who they are, and the body once its session token has been checked.
async fn lead_write<T: serde::de::DeserializeOwned>(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<(Member, T)> {
    let m = lead(st, s, slug).await?;
    let f = body(&m.session, form)?;
    Ok((m, f))
}

pub fn routes() -> Router<St> {
    let small = || DefaultBodyLimit::max(16 * 1024);
    Router::new()
        .route("/api/programs", get(home).post(create))
        .route("/api/programs/{p}/developers", get(developers))
        .route("/api/programs/{p}/developers/addresses", post(addresses).layer(small()))
        .route("/api/programs/{p}/developers/form", post(submit_form).layer(small()))
        .route("/api/programs/{p}/developers/secret", post(secret).layer(small()))
        .route("/api/programs/{p}/developers/keys", post(new_key).layer(small()))
        .route("/api/programs/{p}/developers/keys/revoke", post(revoke_key).layer(small()))
}

async fn made(c: &impl GenericClient, user_id: i64) -> Res<i64> {
    Ok(c.query_one("SELECT count(*) FROM programs WHERE created_by = $1", &[&user_id]).await?.get(0))
}

async fn home_body(st: &St, s: Option<Session>) -> Res<Value> {
    let s = signed(s)?;
    let c = st.pool.get().await?;
    let banned: bool = c.query_one("SELECT trust = 'banned' FROM users WHERE id = $1", &[&s.user.id]).await?.get(0);
    let programs: Vec<Value> = c
        .query(
            "SELECT p.slug, p.name, p.verified FROM program_members m JOIN programs p ON p.id = m.program_id
             WHERE m.user_id = $1 AND m.role = 'lead' ORDER BY p.name, p.slug",
            &[&s.user.id],
        )
        .await?
        .iter()
        .filter(|_| !banned)
        .map(|r| json!({ "slug": r.get::<_, &str>(0), "name": r.get::<_, &str>(1), "verified": r.get::<_, bool>(2) }))
        .collect();
    Ok(json!({
        "csrf": s.csrf(),
        "programs": programs,
        "can_create": !banned && made(&c, s.user.id).await? < programs::MAX_MADE,
    }))
}

async fn home(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(home_body(&st, s).await)
}

#[derive(Deserialize)]
struct CreateForm {
    slug: String,
    name: String,
}

async fn create_body(st: &St, s: Option<Session>, form: Form) -> Res<Value> {
    let s = signed(s)?;
    let f: CreateForm = body(&s, form)?;
    let slug = f.slug.trim();
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Locked so two requests at once can't both fit under the limit.
    let r = tx.query_one("SELECT trust = 'banned' FROM users WHERE id = $1 FOR NO KEY UPDATE", &[&s.user.id]).await?;
    if r.get(0) {
        return Err(err(StatusCode::FORBIDDEN, "A banned account cannot make a program."));
    }
    if made(&tx, s.user.id).await? >= programs::MAX_MADE {
        return Err(refuse(&format!("You can make up to {} programs.", programs::MAX_MADE)));
    }
    let id = programs::insert(&tx, Some(s.user.id), slug, &f.name, "web").await.map_err(refused_or_internal)?;
    tx.execute("INSERT INTO program_members (program_id, user_id, role) VALUES ($1, $2, 'lead')", &[&id, &s.user.id]).await?;
    tx.commit().await?;
    Ok(json!({ "slug": slug }))
}

async fn create(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, form: Form) -> Response {
    reply(create_body(&st, s, form).await)
}

async fn developers_body(st: &St, s: Option<Session>, slug: &str) -> Res<Value> {
    let m = lead(st, s, slug).await?;
    let c = st.pool.get().await?;
    let p = c
        .query_one(
            "SELECT client_secret_hash IS NOT NULL, redirect_uris,
                    (SELECT count(*) FROM app_grants g WHERE g.program_id = programs.id AND g.revoked_at IS NULL
                       AND g.expires_at > now() AND g.token_hash IS NOT NULL),
                    form_url
             FROM programs WHERE id = $1",
            &[&m.program],
        )
        .await?;
    let keys: Vec<Value> = c
        .query(
            "SELECT prefix, COALESCE(name, ''), (extract(epoch FROM created_at) * 1000)::bigint,
                    (extract(epoch FROM last_used_at) * 1000)::bigint
             FROM api_keys WHERE kind = 'program' AND program_id = $1 AND revoked_at IS NULL ORDER BY id",
            &[&m.program],
        )
        .await?
        .iter()
        .map(|r| json!({ "prefix": r.get::<_, &str>(0), "name": r.get::<_, &str>(1), "created_ms": r.get::<_, i64>(2), "last_used_ms": r.get::<_, Option<i64>>(3) }))
        .collect();
    Ok(json!({
        "name": m.name, "client_id": m.slug, "has_secret": p.get::<_, bool>(0), "addresses": p.get::<_, Vec<String>>(1),
        "connected": p.get::<_, i64>(2), "keys": keys,
        "form_url": p.get::<_, &str>(3), "submit_url": format!("{}/submit/{}", st.config.public_url, m.slug),
    }))
}

async fn developers(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>) -> Response {
    reply(developers_body(&st, s, &slug).await)
}

#[derive(Deserialize)]
struct SubmitFormForm {
    url: String,
}

async fn submit_form_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, f): (Member, SubmitFormForm) = lead_write(st, s, slug, form).await?;
    let url = crate::submissions::set_form(&st.pool, m.id(), &m.slug, &f.url).await?;
    Ok(json!({ "form_url": url }))
}

async fn submit_form(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(submit_form_body(&st, s, &slug, form).await)
}

#[derive(Deserialize)]
struct AddressForm {
    addresses: Vec<String>,
}

async fn addresses_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, f): (Member, AddressForm) = lead_write(st, s, slug, form).await?;
    let addresses: Vec<String> = f.addresses.iter().map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect();
    let disconnected = connections::set_addresses(&st.pool, Some(m.id()), &m.slug, &addresses, "lead")
        .await
        .map_err(refused_or_internal)?;
    Ok(json!({ "disconnected": disconnected }))
}

async fn addresses(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(addresses_body(&st, s, &slug, form).await)
}

#[derive(Deserialize)]
struct Empty {}

async fn secret_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, Empty {}) = lead_write(st, s, slug, form).await?;
    let secret = connections::new_secret(&st.pool, Some(m.id()), &m.slug, "lead").await.map_err(refused_or_internal)?;
    Ok(json!({ "client_secret": secret }))
}

async fn secret(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(secret_body(&st, s, &slug, form).await)
}

#[derive(Deserialize)]
struct KeyForm {
    #[serde(default)]
    name: String,
}

async fn new_key_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, f): (Member, KeyForm) = lead_write(st, s, slug, form).await?;
    let live: i64 = st
        .pool
        .get()
        .await?
        .query_one("SELECT count(*) FROM api_keys WHERE kind = 'program' AND program_id = $1 AND revoked_at IS NULL", &[&m.program])
        .await?
        .get(0);
    if live >= LIVE_KEYS {
        return Err(refuse("Revoke a key before making another."));
    }
    let (key, prefix) = programs::new_key(&st.pool, Some(m.id()), &m.slug, Some(&f.name), "lead").await.map_err(refused_or_internal)?;
    Ok(json!({ "key": key, "prefix": prefix }))
}

async fn new_key(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(new_key_body(&st, s, &slug, form).await)
}

#[derive(Deserialize)]
struct PrefixForm {
    prefix: String,
}

async fn revoke_key_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, f): (Member, PrefixForm) = lead_write(st, s, slug, form).await?;
    programs::revoke(&st.pool, Some(m.id()), Some(m.program), &f.prefix, "lead").await.map_err(|e| {
        let mut refused = refused_or_internal(e);
        // Another program's key looks like no key at all.
        if refused.status == StatusCode::BAD_REQUEST {
            refused.status = StatusCode::NOT_FOUND;
        }
        refused
    })?;
    Ok(json!({ "saved": true }))
}

async fn revoke_key(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(revoke_key_body(&st, s, &slug, form).await)
}

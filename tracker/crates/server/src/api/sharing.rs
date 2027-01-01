//! What the public profile shows. Only the person themself reads or changes it.

use axum::extract::State;
use axum::response::Response;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use super::app::{reply, signed};
use crate::auth::{MaybeSignedIn, Session};
use crate::util::Res;
use crate::St;

async fn read(st: &St, user_id: i64) -> Res<Value> {
    let c = st.pool.get().await?;
    let r = c.query_one("SELECT profile_project_details FROM users WHERE id = $1", &[&user_id]).await?;
    Ok(json!({ "project_details": r.get::<_, bool>(0) }))
}

async fn get_body(st: &St, s: Option<Session>) -> Res<Value> {
    read(st, signed(s)?.user.id).await
}

pub async fn get(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(get_body(&st, s).await)
}

/// A switch left out keeps what it was.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SharingRequest {
    #[serde(default)]
    project_details: Option<bool>,
    csrf: String,
}

async fn set_body(st: &St, s: Option<Session>, req: SharingRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    st.pool
        .get()
        .await?
        .execute(
            "UPDATE users SET profile_project_details = COALESCE($2, profile_project_details) WHERE id = $1",
            &[&s.user.id, &req.project_details],
        )
        .await?;
    read(st, s.user.id).await
}

pub async fn set(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<SharingRequest>) -> Response {
    reply(set_body(&st, s, req).await)
}

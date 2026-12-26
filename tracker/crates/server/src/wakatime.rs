use axum::body::Bytes;
use axum::extract::{Query, Request, State};
use axum::http::{header, Extensions, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::intake;
use crate::util::{bearer, err, now, Res};
use crate::St;

const MAX_HEARTBEATS: usize = 1000;
const MAX_BODY: usize = 2 * 1024 * 1024;
const FUTURE_SECS: f64 = 300.0;

#[derive(Deserialize)]
pub struct KeyQ {
    api_key: Option<String>,
}

async fn user_id(st: &St, h: &HeaderMap, ext: &Extensions, q: &KeyQ) -> Res<i64> {
    let ip_key = crate::limits::check_ip(st, crate::limits::Bucket::ApiLookup, ext, h)?;
    let key = bearer(h).or_else(|| q.api_key.clone()).ok_or_else(|| err(StatusCode::UNAUTHORIZED, "missing api key"))?;
    let Some(user_id) = crate::accounts::editor_key_user(st, &key).await? else {
        crate::limits::check(st, crate::limits::Bucket::FailedAuth, &ip_key)?;
        return Err(err(StatusCode::UNAUTHORIZED, "unknown api key"));
    };
    crate::limits::check(st, crate::limits::Bucket::Heartbeats, &user_id.to_string())?;
    Ok(user_id)
}

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).filter(|x| !x.is_empty()).map(|x| x.chars().take(200).collect())
}

fn has_control(v: &Value) -> bool {
    match v {
        Value::String(s) => s.chars().any(char::is_control),
        Value::Array(a) => a.iter().any(has_control),
        Value::Object(m) => m.iter().any(|(k, v)| k.chars().any(char::is_control) || has_control(v)),
        _ => false,
    }
}

async fn store(st: &St, uid: i64, ua: Option<&str>, beats: &[Value], size: usize) -> Res<Vec<(Value, u16)>> {
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let ed = ua.and_then(parallax_core::wakatime::editor);
    let mut out = Vec::with_capacity(beats.len());
    let mut times = Vec::new();
    let mut entity_hashes = Vec::new();
    let mut projects = Vec::new();
    let mut languages = Vec::new();
    let mut editors = Vec::new();
    let mut branches = Vec::new();
    let mut categories = Vec::new();
    let mut writes = Vec::new();
    let limit = now() + FUTURE_SECS;
    for b in beats {
        let Some(time) = b.get("time").and_then(Value::as_f64).filter(|t| t.is_finite() && *t > 0.0 && *t <= limit) else {
            out.push((json!({ "error": "missing time" }), 400));
            continue;
        };
        if has_control(b) {
            out.push((json!({ "error": "bad text" }), 400));
            continue;
        }
        if parallax_core::wakatime::from_agent(b) {
            out.push((json!({ "data": { "id": format!("{uid}-{time}"), "time": time } }), 201));
            continue;
        }
        let project = s(b, "project");
        let entity = s(b, "entity");
        let entity_hash = crate::api::events::heartbeat_entity_hash(project.as_deref(), entity.as_deref());
        let is_write = b.get("is_write").and_then(Value::as_bool).unwrap_or(false);
        times.push(time);
        entity_hashes.push(entity_hash);
        projects.push(project);
        languages.push(s(b, "language"));
        editors.push(ed.clone());
        branches.push(s(b, "branch"));
        categories.push(s(b, "category"));
        writes.push(is_write);
        out.push((json!({ "data": { "id": format!("{uid}-{time}"), "time": time } }), 201));
    }
    if !times.is_empty() {
        // The same lock as a device upload, so a profile save either sees these heartbeats or has already set the preference.
        let hide: bool = tx.query_one("SELECT hide_projects FROM users WHERE id = $1 FOR NO KEY UPDATE", &[&uid]).await?.get(0);
        // Every project an editor reports gets a row, or it would be public and missing from the list that hides it.
        let seen: Vec<(String, f64, f64)> =
            projects.iter().zip(&times).filter_map(|(p, &t): (&Option<String>, &f64)| Some((p.clone()?, t, t))).collect();
        crate::aliases::list_unlisted(&tx, uid, &seen, hide).await?;
        tx.execute(
            "INSERT INTO heartbeats (user_id, time, entity_hash, project, language, editor, branch, category, is_write)
             SELECT $1, * FROM UNNEST($2::float8[], $3::text[], $4::text[], $5::text[], $6::text[], $7::text[], $8::text[], $9::bool[])
             ON CONFLICT DO NOTHING",
            &[&uid, &times, &entity_hashes, &projects, &languages, &editors, &branches, &categories, &writes],
        )
        .await?;
        intake::charge(&tx, st, uid, times.len(), size).await?;
    }
    tx.commit().await?;
    Ok(out)
}

/// The key is checked before the body is read, so nothing of a stranger's is kept.
#[allow(clippy::result_large_err)] // The error is the response to send.
async fn admit(st: &St, request: Request, q: &KeyQ) -> Result<(i64, HeaderMap, Bytes), Response> {
    let (parts, body) = request.into_parts();
    let uid = match user_id(st, &parts.headers, &parts.extensions, q).await {
        Ok(uid) => uid,
        Err(e) => {
            intake::discard(body, MAX_BODY).await;
            return Err(e.into_response());
        }
    };
    let body = intake::read(&parts.headers, body, MAX_BODY).await.map_err(IntoResponse::into_response)?;
    Ok((uid, parts.headers, body))
}

fn parse(body: &Bytes) -> Res<Value> {
    serde_json::from_slice(body).map_err(|_| err(StatusCode::BAD_REQUEST, "invalid json"))
}

pub async fn one(State(st): State<St>, Query(q): Query<KeyQ>, request: Request) -> Res<Response> {
    let (uid, h, body) = match admit(&st, request, &q).await {
        Ok(admitted) => admitted,
        Err(refusal) => return Ok(refusal),
    };
    let v = parse(&body)?;
    let beats = match v {
        Value::Array(_) => return Ok((StatusCode::BAD_REQUEST, Json(json!({ "error": "expected one heartbeat object" }))).into_response()),
        v => vec![v],
    };
    let ua = h.get(header::USER_AGENT).and_then(|v| v.to_str().ok());
    let mut res = store(&st, uid, ua, &beats, body.len()).await?;
    let (body, code) = res.pop().unwrap_or((json!({}), 201));
    Ok((StatusCode::from_u16(code).unwrap_or(StatusCode::CREATED), Json(body)).into_response())
}

pub async fn bulk(State(st): State<St>, Query(q): Query<KeyQ>, request: Request) -> Res<Response> {
    let (uid, h, body) = match admit(&st, request, &q).await {
        Ok(admitted) => admitted,
        Err(refusal) => return Ok(refusal),
    };
    let v = parse(&body)?;
    let beats = match v {
        Value::Array(a) if a.len() > MAX_HEARTBEATS => {
            return Ok((StatusCode::PAYLOAD_TOO_LARGE, Json(json!({ "error": "too many heartbeats" }))).into_response());
        }
        Value::Array(a) => a,
        v => vec![v],
    };
    let ua = h.get(header::USER_AGENT).and_then(|v| v.to_str().ok());
    let res = store(&st, uid, ua, &beats, body.len()).await?;
    let responses: Vec<Value> = res.into_iter().map(|(b, c)| json!([b, c])).collect();
    Ok((StatusCode::ACCEPTED, Json(json!({ "responses": responses }))).into_response())
}

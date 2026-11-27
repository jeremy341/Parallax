use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::util::{bearer, err, hash, now, Res};
use crate::St;

#[derive(Deserialize)]
pub struct KeyQ {
    api_key: Option<String>,
}

async fn user_id(st: &St, h: &HeaderMap, q: &KeyQ) -> Res<i64> {
    let key = bearer(h).or_else(|| q.api_key.clone()).ok_or_else(|| err(StatusCode::UNAUTHORIZED, "missing api key"))?;
    crate::limits::check(st, crate::limits::Bucket::Heartbeats, &hash(&key))?;
    crate::accounts::editor_key_user(st, &key).await?.ok_or_else(|| err(StatusCode::UNAUTHORIZED, "unknown api key"))
}

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).filter(|x| !x.is_empty()).map(|x| x.chars().take(200).collect())
}

/// Direct editor compatibility accepts the same private identities as sealed uploads.
/// Vanilla editor payloads belong on the local relay, where protection happens before upload.
fn validate(b: &Value) -> Result<(), &'static str> {
    use parallax_core::privacy::{is_file_id, is_project_id};
    let m = b.as_object().ok_or("heartbeat metadata must be an object")?;
    let allowed = ["time", "entity", "project", "language", "category", "is_write", "type", "ai_session"];
    if m.keys().any(|k| !allowed.contains(&k.as_str())) {
        return Err("unsupported heartbeat field; use the Parallax local agent relay");
    }
    if !b.get("entity").and_then(Value::as_str).is_some_and(is_file_id) {
        return Err("raw entity paths are unsupported; use the Parallax local agent relay");
    }
    if b.get("project").is_some_and(|v| !v.is_null() && !v.as_str().is_some_and(is_project_id)) {
        return Err("raw project names are unsupported; use the Parallax local agent relay");
    }
    for field in ["language", "category", "ai_session"] {
        if let Some(v) = b.get(field).filter(|v| !v.is_null()) {
            if !v.as_str().is_some_and(|s| s.len() <= 128 && !s.chars().any(char::is_control)) {
                return Err("invalid heartbeat metadata type");
            }
        }
    }
    if b.get("is_write").is_some_and(|v| !v.is_boolean()) || b.get("type").is_some_and(|v| !matches!(v.as_str(), Some("file" | "app"))) {
        return Err("invalid heartbeat metadata type");
    }
    Ok(())
}

async fn store(st: &St, uid: i64, ua: Option<&str>, beats: &[Value]) -> Res<Vec<(Value, u16)>> {
    if beats.len() > 5000 {
        return Err(err(StatusCode::PAYLOAD_TOO_LARGE, "at most 5000 heartbeats per request"));
    }
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Serialize with retention changes so an old heartbeat cannot reappear after deletion.
    let retained: f64 = tx.query_one("SELECT retained_from FROM users WHERE id=$1 FOR NO KEY UPDATE", &[&uid]).await?.get(0);
    let ed = ua.and_then(parallax_core::wakatime::editor).filter(|s| s.len() <= 128 && !s.chars().any(char::is_control));
    let mut out = Vec::with_capacity(beats.len());
    for b in beats {
        if let Err(reason) = validate(b) {
            out.push((json!({"error":"invalid_metadata","reason":reason}), 400));
            continue;
        }
        let Some(time) = b.get("time").and_then(Value::as_f64).filter(|t| t.is_finite() && *t > 0.0 && *t >= retained && *t <= now() + 300.0) else {
            out.push((json!({ "error": "invalid or expired time" }), 400));
            continue;
        };
        if parallax_core::wakatime::from_agent(b) {
            out.push((json!({ "data": { "id": format!("{uid}-{time}"), "time": time } }), 201));
            continue;
        }
        let entity_hash = hash(&s(b, "entity").unwrap_or_default());
        let is_write = b.get("is_write").and_then(Value::as_bool).unwrap_or(false);
        tx.execute(
            "INSERT INTO heartbeats (user_id, time, entity_hash, project, language, editor, category, is_write)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8) ON CONFLICT DO NOTHING",
            &[&uid, &time, &entity_hash, &s(b, "project"), &s(b, "language"), &ed, &s(b, "category"), &is_write],
        )
        .await?;
        out.push((json!({ "data": { "id": format!("{uid}-{time}"), "time": time } }), 201));
    }
    tx.commit().await?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raw_names_paths_and_arbitrary_fields_cannot_use_the_legacy_ingestion_path() {
        let safe = json!({"entity":format!("file:v1:{}","a".repeat(64)),"project":format!("project:v1:{}","b".repeat(64)),"time":100.0,"language":"Rust","type":"file","is_write":true});
        assert_eq!(validate(&safe), Ok(()));
        for (field, value) in [
            ("entity", json!("/home/person/private.rs")),
            ("project", json!("private-customer/repo")),
            ("branch", json!("secret-branch")),
            ("source", json!("file content")),
            ("language", json!({"text":"private"})),
            ("is_write", json!("true")),
        ] {
            let mut payload = safe.clone();
            payload[field] = value;
            assert!(validate(&payload).is_err(), "{field}");
        }
    }
}

fn parse(body: &Bytes) -> Res<Value> {
    serde_json::from_slice(body).map_err(|_| err(StatusCode::BAD_REQUEST, "invalid json"))
}

pub async fn one(State(st): State<St>, h: HeaderMap, Query(q): Query<KeyQ>, body: Bytes) -> Res<Response> {
    let uid = user_id(&st, &h, &q).await?;
    let v = parse(&body)?;
    let beats = match v {
        Value::Array(a) => a,
        v => vec![v],
    };
    let ua = h.get(header::USER_AGENT).and_then(|v| v.to_str().ok());
    let mut res = store(&st, uid, ua, &beats).await?;
    let (body, code) = res.pop().unwrap_or((json!({}), 201));
    Ok((StatusCode::from_u16(code).unwrap_or(StatusCode::CREATED), Json(body)).into_response())
}

pub async fn bulk(State(st): State<St>, h: HeaderMap, Query(q): Query<KeyQ>, body: Bytes) -> Res<Response> {
    let uid = user_id(&st, &h, &q).await?;
    let v = parse(&body)?;
    let beats = match v {
        Value::Array(a) => a,
        v => vec![v],
    };
    let ua = h.get(header::USER_AGENT).and_then(|v| v.to_str().ok());
    let res = store(&st, uid, ua, &beats).await?;
    let responses: Vec<Value> = res.into_iter().map(|(b, c)| json!([b, c])).collect();
    Ok((StatusCode::ACCEPTED, Json(json!({ "responses": responses }))).into_response())
}

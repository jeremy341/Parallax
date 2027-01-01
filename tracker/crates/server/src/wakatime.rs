use axum::body::Bytes;
use axum::extract::{Query, RawPathParams, Request, State};
use axum::http::{header, Extensions, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::intake;
use crate::limits::Bucket;
use crate::util::{bearer, err, now, Res};
use crate::St;

/// Hackatime takes 100. Installed relays pass on a plugin's batch as it came, up to this many, and drop a refused one.
const MAX_HEARTBEATS: usize = 1000;
const MAX_BODY: usize = 2 * 1024 * 1024;
const FUTURE_SECS: f64 = 300.0;

#[derive(Deserialize)]
pub struct KeyQ {
    api_key: Option<String>,
}

/// The account an editor key belongs to. `named` is the `:id` of a Hackatime path: "current" or that same account.
/// Anyone else's is answered as an unknown key is.
pub(crate) async fn key_user(st: &St, h: &HeaderMap, ext: &Extensions, q: &KeyQ, named: Option<&str>, bucket: Bucket) -> Res<i64> {
    let ip_key = crate::limits::check_ip(st, Bucket::ApiLookup, ext, h)?;
    let unauthorized = || err(StatusCode::UNAUTHORIZED, "Unauthorized");
    let key = bearer(h).or_else(|| q.api_key.clone()).ok_or_else(unauthorized)?;
    let Some(user_id) = crate::accounts::editor_key_user(st, &key).await? else {
        crate::limits::check(st, Bucket::FailedAuth, &ip_key)?;
        return Err(unauthorized());
    };
    crate::limits::check(st, bucket, &user_id.to_string())?;
    if let Some(named) = named.filter(|n| *n != "current") {
        let own: bool = st
            .pool
            .get()
            .await?
            .query_one(
                "SELECT id::text = $2 OR username = lower($2) OR COALESCE(slack_id = $2, FALSE) FROM users WHERE id = $1",
                &[&user_id, &named],
            )
            .await?
            .get(0);
        if !own {
            return Err(unauthorized());
        }
    }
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

/// A number, or a string holding a number or a date, as Hackatime takes it.
fn time_of(b: &Value) -> Option<f64> {
    match b.get("time")? {
        Value::String(t) => t.trim().parse().ok().or_else(|| crate::api::read::parse_time(t)),
        t => t.as_f64(),
    }
}

/// The columns of Hackatime's heartbeat record that a client can fill.
const SENT: &[&str] = &[
    "ai_input_tokens", "ai_line_changes", "ai_model", "ai_output_tokens", "ai_prompt_length", "ai_session", "ai_subscription_plan",
    "branch", "category", "cursorpos", "editor", "entity", "human_line_changes", "is_write", "language", "line_additions",
    "line_deletions", "lineno", "lines", "machine", "operating_system", "project", "project_root_count", "type",
];
/// Columns Parallax keeps nothing for.
const EMPTY: &[&str] = &["deleted_at", "fields_hash", "ip_address", "ja4_id", "ysws_program"];

/// What a stored heartbeat is answered with: Hackatime's record, echoing the owner's own fields, and `data`.
fn answer(b: &Value, uid: i64, time: f64, ua: Option<&str>, editor: Option<&str>) -> Value {
    let id = format!("{uid}-{time}");
    let mut out: Map<String, Value> = SENT.iter().map(|k| (k.to_string(), b.get(*k).cloned().unwrap_or(Value::Null))).collect();
    out.extend(EMPTY.iter().map(|k| (k.to_string(), Value::Null)));
    if let Some(editor) = editor {
        out.insert("editor".into(), json!(editor));
    }
    let sent_ua = s(b, "user_agent").or_else(|| s(b, "plugin"));
    let stamp = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    for (k, v) in [
        ("id", json!(id)),
        ("user_id", json!(uid)),
        ("time", json!(time)),
        ("user_agent", json!(sent_ua.as_deref().or(ua))),
        ("dependencies", b.get("dependencies").filter(|d| d.is_array()).cloned().unwrap_or_else(|| json!([]))),
        ("source_type", json!("direct_entry")),
        ("created_at", json!(stamp)),
        ("updated_at", json!(stamp)),
        ("data", json!({ "id": id, "time": time })),
    ] {
        out.insert(k.into(), v);
    }
    Value::Object(out)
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
        let Some(time) = time_of(b).filter(|t| t.is_finite() && *t > 0.0 && *t <= limit) else {
            let error = "time must be a Unix epoch timestamp or parseable date";
            out.push((json!({ "error": error, "type": "HeartbeatIngest::InvalidHeartbeatTime" }), 422));
            continue;
        };
        if has_control(b) {
            out.push((json!({ "error": "bad text" }), 400));
            continue;
        }
        if parallax_core::wakatime::from_agent(b) {
            out.push((answer(b, uid, time, ua, ed.as_deref()), 201));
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
        out.push((answer(b, uid, time, ua, ed.as_deref()), 201));
    }
    if !times.is_empty() {
        // The same lock as a device upload, so a profile save either sees these heartbeats or has already set the preference.
        let hide: bool = tx.query_one("SELECT hide_projects FROM users WHERE id = $1 FOR NO KEY UPDATE", &[&uid]).await?.get(0);
        // Every project an editor reports gets a row, or it would be public and missing from the list that hides it.
        let seen: Vec<(String, f64, f64)> =
            projects.iter().zip(&times).filter_map(|(p, &t): (&Option<String>, &f64)| Some((p.clone()?, t, t))).collect();
        // What the person deleted is answered as stored and dropped, so the plugin does not send it again.
        let erased = crate::history::load(&*tx, uid).await?;
        let seen: Vec<(String, f64, f64)> = seen.into_iter().filter(|(p, t, _)| !erased.gone(*t, Some(p))).collect();
        crate::aliases::list_unlisted(&tx, uid, &seen, hide).await?;
        let keep: Vec<bool> = times.iter().zip(&projects).map(|(&t, p)| !erased.gone(t, p.as_deref())).collect();
        fn retain<T>(list: &mut Vec<T>, keep: &[bool]) {
            let mut keep = keep.iter();
            list.retain(|_| keep.next() == Some(&true));
        }
        retain(&mut times, &keep);
        retain(&mut entity_hashes, &keep);
        retain(&mut projects, &keep);
        retain(&mut languages, &keep);
        retain(&mut editors, &keep);
        retain(&mut branches, &keep);
        retain(&mut categories, &keep);
        retain(&mut writes, &keep);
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
async fn admit(st: &St, path: RawPathParams, request: Request, q: &KeyQ) -> Result<(i64, HeaderMap, Bytes), Response> {
    let (parts, body) = request.into_parts();
    let named = path.iter().find(|(k, _)| *k == "id").map(|(_, v)| v);
    let uid = match key_user(st, &parts.headers, &parts.extensions, q, named, Bucket::Heartbeats).await {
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

fn bad_request(msg: &str) -> Response {
    (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response()
}

pub async fn one(State(st): State<St>, path: RawPathParams, Query(q): Query<KeyQ>, request: Request) -> Res<Response> {
    let (uid, h, body) = match admit(&st, path, request, &q).await {
        Ok(admitted) => admitted,
        Err(refusal) => return Ok(refusal),
    };
    // A list on the single path: Hackatime takes its first.
    let beat = match parse(&body)? {
        Value::Array(a) => a.into_iter().next(),
        v => Some(v),
    };
    let Some(beat) = beat.filter(|b| b.as_object().is_some_and(|o| !o.is_empty())) else {
        return Ok(bad_request("No data provided..."));
    };
    let ua = h.get(header::USER_AGENT).and_then(|v| v.to_str().ok());
    let mut res = store(&st, uid, ua, &[beat], body.len()).await?;
    let (body, code) = res.pop().unwrap_or((json!({}), 201));
    let code = if code == 201 { 202 } else { code };
    Ok((StatusCode::from_u16(code).unwrap_or(StatusCode::ACCEPTED), Json(body)).into_response())
}

pub async fn bulk(State(st): State<St>, path: RawPathParams, Query(q): Query<KeyQ>, request: Request) -> Res<Response> {
    let (uid, h, body) = match admit(&st, path, request, &q).await {
        Ok(admitted) => admitted,
        Err(refusal) => return Ok(refusal),
    };
    // A list, or `{"heartbeats": [...]}`. One object alone is still taken as one heartbeat.
    let beats = match parse(&body)? {
        Value::Array(a) => a,
        Value::Object(mut o) => match o.remove("heartbeats") {
            Some(Value::Array(a)) => a,
            Some(_) => Vec::new(),
            None if o.is_empty() => Vec::new(),
            None => vec![Value::Object(o)],
        },
        _ => Vec::new(),
    };
    if beats.is_empty() {
        return Ok(bad_request("No data provided..."));
    }
    if beats.len() > MAX_HEARTBEATS {
        return Ok(bad_request(&format!("Too many heartbeats in a single request (max {MAX_HEARTBEATS})")));
    }
    let ua = h.get(header::USER_AGENT).and_then(|v| v.to_str().ok());
    let res = store(&st, uid, ua, &beats, body.len()).await?;
    let responses: Vec<Value> = res.into_iter().map(|(b, c)| json!([b, c])).collect();
    Ok((StatusCode::CREATED, Json(json!({ "responses": responses }))).into_response())
}

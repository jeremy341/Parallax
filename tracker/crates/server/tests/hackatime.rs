mod common;

use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::IntoResponse;
use axum::Json;
use common::review::{ago, counted, person, Person};
use common::TestApp;
use parallax_server::hackatime::send_due;
use parallax_server::util::now;
use serde_json::{json, Value};

const KEY: &str = "hk-0123456789-secret";

#[derive(Default)]
struct Fake {
    /// The status for every request; 0 means answer normally.
    status: u16,
    /// Refuse each heartbeat inside an accepted bulk request.
    reject: bool,
    auth: Vec<String>,
    paths: Vec<String>,
    beats: Vec<Value>,
    summaries: Value,
}

type Shared = Arc<Mutex<Fake>>;

async fn answer(State(fake): State<Shared>, method: Method, uri: Uri, headers: HeaderMap, body: String) -> axum::response::Response {
    let mut f = fake.lock().unwrap();
    f.auth.push(headers.get("authorization").and_then(|v| v.to_str().ok()).unwrap_or("").to_string());
    f.paths.push(uri.to_string());
    if f.status != 0 {
        return (StatusCode::from_u16(f.status).unwrap(), "no").into_response();
    }
    if method == Method::POST {
        let sent: Vec<Value> = serde_json::from_str(&body).unwrap();
        let status = if f.reject { 422 } else { 201 };
        let responses: Vec<Value> = sent.iter().map(|_| json!([{}, status])).collect();
        if !f.reject {
            f.beats.extend(sent);
        }
        return (StatusCode::CREATED, Json(json!({ "responses": responses }))).into_response();
    }
    if uri.path().ends_with("/summaries") {
        return Json(f.summaries.clone()).into_response();
    }
    if uri.path() == "/api/hackatime/v1/users/current" {
        return Json(json!({ "data": {} })).into_response();
    }
    StatusCode::NOT_FOUND.into_response()
}

async fn start() -> (TestApp, Shared) {
    let fake = Shared::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let router = axum::Router::new().fallback(answer).with_state(fake.clone());
    tokio::spawn(async move { axum::serve(listener, router).await });
    (TestApp::with(&[("PARALLAX_HACKATIME_URL", &url)]).await, fake)
}

async fn connect(p: &mut Person<'_>) {
    let r = p.send("/api/app/hackatime/key", json!({ "api_key": KEY })).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
}

async fn turn_on(app: &TestApp, p: &mut Person<'_>) {
    let r = p.send("/api/app/hackatime/send", json!({ "on": true })).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    // As if it had been turned on before the time the test made.
    app.exec(&format!("UPDATE hackatime_accounts SET send_since = 0 WHERE user_id = {}", p.id)).await;
}

async fn pass(app: &TestApp) -> usize {
    app.exec("UPDATE hackatime_accounts SET next_attempt_at = now() - interval '1 second', leased_until = NULL").await;
    send_due(&app.st, now()).await.unwrap()
}

fn hackatime_sum(beats: &[Value]) -> f64 {
    let mut times: Vec<f64> = beats.iter().map(|b| b["time"].as_f64().unwrap()).collect();
    times.sort_by(f64::total_cmp);
    times.windows(2).map(|w| (w[1] - w[0]).min(120.0)).sum()
}

#[tokio::test]
async fn the_key_is_checked_kept_private_and_only_the_owners() {
    let (app, fake) = start().await;
    let mut ada = person(&app, "Ada").await;
    let mut bob = person(&app, "Bob").await;

    fake.lock().unwrap().status = 401;
    let r = ada.send("/api/app/hackatime/key", json!({ "api_key": KEY })).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.body);
    assert_eq!(app.count("SELECT count(*) FROM hackatime_accounts WHERE user_id = $1", ada.id).await, 0);
    fake.lock().unwrap().status = 0;

    connect(&mut ada).await;
    assert_eq!(fake.lock().unwrap().auth.last().unwrap(), &format!("Bearer {KEY}"));
    let mine = ada.read("/api/app/hackatime").await;
    assert_eq!(mine["connected"], true);
    assert_eq!(mine["send"], false, "off until turned on");
    assert!(!mine.to_string().contains(KEY));
    let export = ada.get("/settings/export").await;
    assert_eq!(export.status, StatusCode::OK);
    assert!(export.body.contains("hackatime_imports") && !export.body.contains(KEY));

    // Somebody else sees nothing of it and cannot act on it.
    assert_eq!(bob.read("/api/app/hackatime").await["connected"], false);
    assert_eq!(bob.send("/api/app/hackatime/send", json!({ "on": true })).await.status, StatusCode::CONFLICT);
    assert_eq!(bob.send("/api/app/hackatime/import", json!({})).await.status, StatusCode::CONFLICT);
    assert_eq!(bob.send("/api/app/hackatime/remove", json!({})).await.status, StatusCode::OK);
    assert_eq!(ada.read("/api/app/hackatime").await["connected"], true);

    let stale = ada.send("/api/app/hackatime/remove", json!({ "csrf": "nope" })).await;
    assert_eq!(stale.status, StatusCode::FORBIDDEN);
    assert_eq!(app.api(Method::GET, "/api/app/hackatime", None, None).await.status, StatusCode::UNAUTHORIZED);
    app.finish().await;
}

#[tokio::test]
async fn imported_time_is_shown_apart_and_never_counted() {
    let (app, fake) = start().await;
    let mut ada = person(&app, "Ada").await;
    let bob = person(&app, "Bob").await;
    connect(&mut ada).await;
    let day = common::review::date(ago(2.0));
    fake.lock().unwrap().summaries = json!({ "data": [
        { "range": { "date": day }, "projects": [{ "name": "old/site", "total_seconds": 3600 }, { "name": "", "total_seconds": 60 }, { "name": "one/beat", "total_seconds": 0 }] }
    ]});
    let before = ada.read("/api/app/dashboard").await["today"].clone();
    let r = ada.send("/api/app/hackatime/import", json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let path = fake.lock().unwrap().paths.last().unwrap().clone();
    assert!(path.starts_with("/api/hackatime/v1/users/current/summaries?start=") && path.contains("&timezone="), "{path}");
    // A second import replaces, not adds.
    ada.send("/api/app/hackatime/import", json!({})).await;
    let got = ada.read("/api/app/hackatime").await;
    assert_eq!(got["imported"]["seconds"], 3660.0);
    assert_eq!(got["imported"]["parallax_seconds"], 0.0);
    assert_eq!(got["imported"]["projects"][0]["name"], "old/site");
    assert_eq!(ada.read("/api/app/dashboard").await["today"], before);
    assert_eq!(app.count("SELECT count(*) FROM user_days WHERE user_id = $1", ada.id).await, 0);
    assert_eq!(app.count("SELECT count(*) FROM hackatime_days WHERE user_id = $1", bob.id).await, 0);
    assert!(ada.get("/settings/export").await.body.contains("old/site"));

    // An answer of another shape changes nothing.
    fake.lock().unwrap().summaries = json!({ "something": "else" });
    assert_eq!(ada.send("/api/app/hackatime/import", json!({})).await.status, StatusCode::BAD_GATEWAY);
    assert_eq!(ada.read("/api/app/hackatime").await["imported"]["seconds"], 3660.0);

    ada.send("/api/app/hackatime/remove", json!({})).await;
    assert_eq!(app.count("SELECT count(*) FROM hackatime_days WHERE user_id = $1", ada.id).await, 0);
    app.finish().await;
}

#[tokio::test]
async fn an_exported_file_is_read_without_a_key() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    // Larger than the usual limit for a request from the dashboard.
    let beats: Vec<Value> = (0..600)
        .map(|i| json!({ "time": format!("2026-03-01T{:02}:{:02}:00Z", 9 + i / 60, i % 60), "project": "old/site" }))
        .collect();
    let body = json!({ "export": { "heartbeats": beats } });
    assert!(body.to_string().len() > 16 * 1024);
    let r = ada.send("/api/app/hackatime/file", body).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let got = ada.read("/api/app/hackatime").await;
    assert_eq!(got["connected"], false);
    assert_eq!(got["imported"]["seconds"], 599.0 * 60.0);
    let bad = ada.send("/api/app/hackatime/file", json!({ "export": { "heartbeats": [{ "time": "yesterday" }] } })).await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    // Someone not signed in is turned away before the file is read.
    let stranger = app.browser().post("/api/app/hackatime/file", &[("not", "a file")]).await;
    assert_eq!(stranger.status, StatusCode::UNAUTHORIZED, "{}", stranger.body);
    app.finish().await;
}

#[tokio::test]
async fn counted_time_is_sent_once_and_only_after_turning_it_on() {
    let (app, fake) = start().await;
    let mut ada = person(&app, "Ada").await;
    let bob = person(&app, "Bob").await;
    connect(&mut ada).await;
    let start = ago(1.0) + 3_600.0;
    counted(&app, &ada, "ada/game", start, start + 1_800.0).await;
    counted(&app, &ada, "ada/secret", start + 4_000.0, start + 5_000.0).await;
    counted(&app, &bob, "bob/thing", start, start + 1_800.0).await;
    app.exec("UPDATE projects SET hidden = TRUE WHERE id = 'ada/secret'").await;
    app.exec(&format!(
        "INSERT INTO heartbeats (user_id, time, entity_hash, project, language) VALUES ({}, {}, 'x', 'ada/game', 'Rust')",
        ada.id,
        start + 200.0
    ))
    .await;

    assert_eq!(pass(&app).await, 0, "off by default");
    turn_on(&app, &mut ada).await;
    let n = pass(&app).await;
    assert!(n > 0);
    let beats = fake.lock().unwrap().beats.clone();
    assert_eq!(beats.len(), n);
    assert!(beats.iter().all(|b| b["project"] == "ada/game" && b["entity"] == "parallax" && b["editor"] == "parallax"));
    assert!(beats.iter().any(|b| b["language"] == "Rust"));
    // The first two minutes stand behind the first heartbeat, which has nothing before it here.
    assert!((hackatime_sum(&beats) - (1_800.0 - 120.0)).abs() < 1.0, "{}", hackatime_sum(&beats));

    assert_eq!(pass(&app).await, 0, "nothing is sent twice");
    // The stretch grew: only the new part goes.
    counted(&app, &ada, "ada/game", start + 1_800.0, start + 2_100.0).await;
    assert!(pass(&app).await > 0);
    let all = fake.lock().unwrap().beats.clone();
    assert!(all[n..].iter().all(|b| b["time"].as_f64().unwrap() > start + 1_800.0));
    assert!((hackatime_sum(&all) - (2_100.0 - 120.0)).abs() < 1.0);
    app.finish().await;
}

#[tokio::test]
async fn failures_are_retried_later_and_a_refused_key_stops_it() {
    let (app, fake) = start().await;
    let mut ada = person(&app, "Ada").await;
    connect(&mut ada).await;
    let start = ago(1.0) + 3_600.0;
    counted(&app, &ada, "ada/game", start, start + 1_800.0).await;
    turn_on(&app, &mut ada).await;

    for (status, reject, label) in [(500, false, "http"), (429, false, "rate-limited"), (0, true, "rejected")] {
        {
            let mut f = fake.lock().unwrap();
            (f.status, f.reject) = (status, reject);
        }
        assert_eq!(pass(&app).await, 0);
        assert_eq!(ada.read("/api/app/hackatime").await["last_error"], label);
    }
    // Waiting for its time: nothing is asked of Hackatime before it.
    let asked = fake.lock().unwrap().paths.len();
    send_due(&app.st, now()).await.unwrap();
    assert_eq!(fake.lock().unwrap().paths.len(), asked);
    assert_eq!(app.count("SELECT attempts::bigint FROM hackatime_accounts WHERE user_id = $1", ada.id).await, 3);
    assert_eq!(app.count("SELECT count(*) FROM hackatime_sent WHERE user_id = $1", ada.id).await, 0);

    fake.lock().unwrap().status = 401;
    fake.lock().unwrap().reject = false;
    assert_eq!(pass(&app).await, 0);
    let got = ada.read("/api/app/hackatime").await;
    assert_eq!(got["send"], false);
    assert!(got["stopped_reason"].as_str().unwrap().contains("no longer accepts"), "{got}");
    let asked = fake.lock().unwrap().paths.len();
    assert_eq!(pass(&app).await, 0);
    assert_eq!(fake.lock().unwrap().paths.len(), asked, "no more requests after a 401");

    fake.lock().unwrap().status = 0;
    turn_on(&app, &mut ada).await;
    assert!(pass(&app).await > 0);
    assert_eq!(ada.read("/api/app/hackatime").await["stopped_reason"], Value::Null);
    app.finish().await;
}

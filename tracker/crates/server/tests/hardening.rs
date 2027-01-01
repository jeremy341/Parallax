//! The limits and privacy rules an outsider could otherwise lean on.

mod common;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use common::{user_id, Browser, Chain, Resp, TestApp};
use parallax_server::{accounts, db, signals};
use serde_json::{json, Value};

const DAY: f64 = 86_400.0;
/// 2026-06-01 00:00 UTC.
const JUNE: f64 = 1_780_272_000.0;

async fn post(app: &TestApp, path: &str, token: Option<&str>, content_type: Option<&str>, body: impl Into<Body>) -> Resp {
    let mut request = Request::builder().method(Method::POST).uri(path).header(header::USER_AGENT, "parallaxd/9.9.9");
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    if let Some(content_type) = content_type {
        request = request.header(header::CONTENT_TYPE, content_type);
    }
    app.send(request.body(body.into()).unwrap()).await
}

async fn upload(app: &TestApp, token: &str, events: &[Value]) -> Resp {
    app.api(Method::POST, "/api/v1/events", Some(json!({ "events": events })), Some(token)).await
}

async fn signed_in<'a>(app: &'a TestApp) -> (Browser<'a>, i64) {
    let mut b = app.browser();
    b.sign_in("Ada Lovelace", "ada@example.com").await;
    let uid = user_id(app, "ada").await;
    (b, uid)
}

#[tokio::test]
async fn nothing_of_an_upload_is_parsed_for_a_stranger() {
    let app = TestApp::new().await;
    let (mut b, _) = signed_in(&app).await;
    let token = b.pair("laptop").await;
    for path in ["/api/v1/events", "/api/v1/tokens"] {
        let stranger = post(&app, path, None, Some("application/json"), "not json").await;
        assert_eq!(stranger.status, StatusCode::UNAUTHORIZED, "{path}: {}", stranger.body);
        let guessed = post(&app, path, Some("kd_guess"), Some("application/json"), "not json").await;
        assert_eq!(guessed.status, StatusCode::UNAUTHORIZED, "{path}: {}", guessed.body);
        let untyped = post(&app, path, Some(&token), None, "{}").await;
        assert_eq!(untyped.status, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{path}: {}", untyped.body);
    }
    let many = json!({ "events": vec![1; 5001] }).to_string();
    let over = post(&app, "/api/v1/events", Some(&token), Some("application/json"), many).await;
    assert_eq!(over.status, StatusCode::PAYLOAD_TOO_LARGE, "{}", over.body);
    let huge = post(&app, "/api/v1/events", Some(&token), Some("application/json"), " ".repeat(8 * 1024 * 1024 + 1)).await;
    assert_eq!(huge.status, StatusCode::PAYLOAD_TOO_LARGE, "{}", huge.body);
    app.finish().await;
}

#[tokio::test]
async fn one_account_cannot_take_every_upload_place() {
    let app = TestApp::new().await;
    let (mut b, uid) = signed_in(&app).await;
    let token = b.pair("laptop").await;
    let held = [app.st.receiving.try_enter(uid), app.st.receiving.try_enter(uid)];
    assert!(held.iter().all(Option::is_some));
    let busy = upload(&app, &token, &[]).await;
    assert_eq!(busy.status, StatusCode::SERVICE_UNAVAILABLE, "{}", busy.body);
    assert!(busy.headers.contains_key(header::RETRY_AFTER));
    drop(held);
    assert_eq!(upload(&app, &token, &[]).await.status, StatusCode::OK);
    app.finish().await;
}

#[tokio::test]
async fn a_full_day_refuses_the_batch_whole_and_takes_it_later() {
    let app = TestApp::with(&[("PARALLAX_DAILY_UPLOAD_ROWS", "3")]).await;
    let (mut b, uid) = signed_in(&app).await;
    let token = b.pair("laptop").await;
    let mut chain = Chain::default();
    chain.editing("acme/app", JUNE, JUNE + 60.0);
    chain.editing("acme/app", JUNE + 600.0, JUNE + 660.0);
    let events = chain.events;
    const STORED: &str = "SELECT count(*) FROM events WHERE device_id IN (SELECT id FROM devices WHERE user_id = $1)";

    assert_eq!(upload(&app, &token, &events[..2]).await.status, StatusCode::OK);
    let refused = upload(&app, &token, &events[2..]).await;
    assert_eq!(refused.status, StatusCode::TOO_MANY_REQUESTS, "{}", refused.body);
    assert!(refused.body.contains("daily_quota"), "{}", refused.body);
    assert!(refused.headers.contains_key(header::RETRY_AFTER));
    assert_eq!(app.count(STORED, uid).await, 2, "nothing of the refused batch is kept");

    app.exec("UPDATE upload_usage SET day = day - 1").await;
    let again = upload(&app, &token, &events[2..]).await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.body);
    assert_eq!(app.count(STORED, uid).await, 4);
    app.finish().await;
}

#[tokio::test]
async fn a_new_computer_past_the_limit_retires_the_longest_unseen() {
    let app = TestApp::new().await;
    let (mut b, uid) = signed_in(&app).await;
    app.exec(&format!(
        "INSERT INTO devices (user_id, token_hash, name, os, last_seen_at)
         SELECT {uid}, 'cap-' || i, 'old ' || i, 'linux', now() - make_interval(days => 40 - i) FROM generate_series(1, 25) i"
    ))
    .await;
    let token = b.pair("new").await;
    assert_eq!(app.count("SELECT count(*) FROM devices WHERE user_id = $1 AND revoked_at IS NULL", uid).await, 25);
    let c = app.st.pool.get().await.unwrap();
    let retired: String = c.query_one("SELECT string_agg(name, ',') FROM devices WHERE revoked_at IS NOT NULL", &[]).await.unwrap().get(0);
    drop(c);
    assert_eq!(retired, "old 1");
    assert_eq!(upload(&app, &token, &[]).await.status, StatusCode::OK);
    app.finish().await;
}

#[tokio::test]
async fn a_banned_account_stores_nothing_more() {
    let app = TestApp::new().await;
    let (mut b, uid) = signed_in(&app).await;
    let token = b.pair("laptop").await;
    let key = accounts::new_editor_key(&app.st, uid).await.ok().unwrap();
    let beat = json!({ "time": parallax_server::util::now().floor() - 60.0, "entity": "/x/a.rs", "project": "acme" });
    let heartbeats = "/api/v1/users/current/heartbeats";
    assert_eq!(app.api(Method::POST, heartbeats, Some(beat.clone()), Some(&key)).await.status, StatusCode::ACCEPTED);

    app.exec("UPDATE users SET trust = 'banned'").await;
    let events = upload(&app, &token, &[]).await;
    assert_eq!(events.status, StatusCode::FORBIDDEN, "not 401, which would make a device forget it is linked: {}", events.body);
    let tokens = app.api(Method::POST, "/api/v1/tokens", Some(json!({ "hours": [] })), Some(&token)).await;
    assert_eq!(tokens.status, StatusCode::FORBIDDEN, "{}", tokens.body);
    assert_eq!(app.api(Method::POST, heartbeats, Some(beat), Some(&key)).await.status, StatusCode::UNAUTHORIZED);
    app.finish().await;
}

#[tokio::test]
async fn one_export_at_a_time() {
    let app = TestApp::new().await;
    let (mut b, uid) = signed_in(&app).await;
    let running = app.st.exports.try_enter(uid).expect("free");
    let second = b.get("/settings/export").await;
    assert_eq!(second.status, StatusCode::TOO_MANY_REQUESTS, "{}", second.body);
    drop(running);
    assert_eq!(b.get("/settings/export").await.status, StatusCode::OK);
    app.finish().await;
}

#[tokio::test]
async fn editor_projects_get_rows_that_can_be_hidden() {
    let app = TestApp::new().await;
    let (_, uid) = signed_in(&app).await;
    let key = accounts::new_editor_key(&app.st, uid).await.ok().unwrap();
    let beat = json!({ "time": parallax_server::util::now().floor() - 60.0, "entity": "/x/a.rs", "project": "ada/side" });
    assert_eq!(app.api(Method::POST, "/api/v1/users/current/heartbeats", Some(beat), Some(&key)).await.status, StatusCode::ACCEPTED);
    const ROWS: &str = "SELECT count(*) FROM projects WHERE user_id = $1 AND id = 'ada/side' AND NOT hidden AND repo_url = 'https://github.com/ada/side'";
    assert_eq!(app.count(ROWS, uid).await, 1);

    // What was stored before the rows were made is given them by the migration, hidden as the person chose.
    app.exec("DELETE FROM projects; UPDATE users SET hide_projects = TRUE; DROP TABLE upload_usage; DELETE FROM schema_migrations WHERE version = 24").await;
    db::migrate(&app.st.pool).await.unwrap();
    assert_eq!(app.count("SELECT count(*) FROM projects WHERE user_id = $1 AND id = 'ada/side' AND hidden", uid).await, 1);
    app.finish().await;
}

#[tokio::test]
async fn strangers_see_days_not_times() {
    let app = TestApp::new().await;
    let (_, uid) = signed_in(&app).await;
    let key = accounts::new_editor_key(&app.st, uid).await.ok().unwrap();
    app.exec(&format!(
        "INSERT INTO devices (user_id, token_hash, name, os) VALUES ({uid}, 'days', 'test', 'linux');
         INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule)
           SELECT id, {uid}, {start}, {end}, 'acme/app', 'editing', 'credit_v5' FROM devices WHERE token_hash = 'days';
         INSERT INTO projects (user_id, id, first_seen, last_seen) VALUES ({uid}, 'acme/app', {start}, {end})",
        start = JUNE + 3600.0,
        end = JUNE + 4200.0
    ))
    .await;

    // Ten minutes before the work began: a stranger is told the day's total, the owner what the window holds.
    let narrow = "/api/v1/users/ada/stats?start_date=2026-06-01T00:40:00Z&end_date=2026-06-01T00:50:00Z&total_seconds=true";
    assert_eq!(app.api(Method::GET, narrow, None, None).await.json()["total_seconds"], 600);
    assert_eq!(app.api(Method::GET, narrow, None, Some(&key)).await.json()["total_seconds"], 0);

    let details = "/api/v1/users/ada/projects/details?start=2026-06-01&end=2026-06-03";
    let seen = app.api(Method::GET, details, None, None).await.json();
    assert_eq!(seen["projects"][0]["first_heartbeat"], "2026-06-01T00:00:00Z", "{seen}");
    assert_eq!(seen["projects"][0]["last_heartbeat"], "2026-06-01T00:00:00Z", "{seen}");
    let own = app.api(Method::GET, details, None, Some(&key)).await.json();
    assert_eq!(own["projects"][0]["first_heartbeat"], "2026-06-01T01:00:00Z", "{own}");

    let page = app.api(Method::GET, "/api/app/profile/project?username=ada&name=acme%2Fapp", None, None).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert_eq!(page.json()["first_seen"], "2026-06-01T00:00:00+00:00", "{}", page.body);
    app.finish().await;
}

#[tokio::test]
async fn a_long_history_of_input_is_read_in_pages() {
    let app = TestApp::new().await;
    let (_, uid) = signed_in(&app).await;
    // 45,000 minutes of sampled input, past two pages.
    app.exec(&format!(
        "INSERT INTO devices (user_id, token_hash, name, os) VALUES ({uid}, 'pages', 'test', 'linux');
         INSERT INTO events (device_id, seq, ts, kind, body)
           SELECT d.id, i, {JUNE} + i * 60, 'present', '{{\"input\":\"fffffffffffffff\"}}'
           FROM devices d, generate_series(1, 45000) i WHERE d.token_hash = 'pages'"
    ))
    .await;
    let Ok(Some(read)) = signals::user_observed_input(&app.st, uid, JUNE, JUNE + 40.0 * DAY).await else { panic!("no input read") };
    let seconds: f64 = read.iter().map(|(start, end)| end - start).sum();
    assert!(seconds > 44_000.0 * 60.0, "every page counts: {seconds}");
    app.finish().await;
}

#[tokio::test]
async fn downloads_are_files_from_the_release_folder_only() {
    let dir = std::env::temp_dir().join(format!("parallax-hardening-{}", std::process::id()));
    let folder = dir.join("1.2.0").join("linux-x86_64");
    std::fs::create_dir_all(folder.join("sub")).unwrap();
    std::fs::write(folder.join("parallax"), b"0123456789").unwrap();
    let app = TestApp::with(&[("PARALLAX_DOWNLOADS", dir.to_str().unwrap())]).await;

    let file = app.api(Method::GET, "/download/1.2.0/linux-x86_64/parallax", None, None).await;
    assert_eq!((file.status, file.body.as_str()), (StatusCode::OK, "0123456789"));
    assert_eq!(file.headers[header::CONTENT_TYPE], "application/octet-stream");
    assert_eq!(file.headers[header::CONTENT_LENGTH], "10");
    assert!(file.headers[header::CACHE_CONTROL].to_str().unwrap().contains("immutable"));

    let part = Request::builder().uri("/download/1.2.0/linux-x86_64/parallax").header(header::RANGE, "bytes=2-4").body(Body::empty()).unwrap();
    let part = app.send(part).await;
    assert_eq!((part.status, part.body.as_str()), (StatusCode::PARTIAL_CONTENT, "234"));

    for missing in ["/download/1.2.0/linux-x86_64/sub", "/download/1.2.0/linux-x86_64/absent", "/download/latest/manifest.json"] {
        assert_eq!(app.api(Method::GET, missing, None, None).await.status, StatusCode::NOT_FOUND, "{missing}");
    }
    app.finish().await;
    let _ = std::fs::remove_dir_all(dir);
}

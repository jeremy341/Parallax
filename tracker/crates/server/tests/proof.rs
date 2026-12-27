//! Proof requests from end to end: asking, sending pictures, who may see them, deciding and forgetting.

mod common;

use std::path::PathBuf;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use common::{user_id, Browser, Resp, TestApp};
use parallax_server::{accounts, proof, util::now};
use serde_json::{json, Value};

const DAY: f64 = 86_400.0;
const H: f64 = 3600.0;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        let mut b = [0u8; 8];
        getrandom::fill(&mut b).unwrap();
        Folder(std::env::temp_dir().join(format!("parallax-proof-test-{:016x}", u64::from_le_bytes(b))))
    }

    async fn app(&self) -> TestApp {
        TestApp::with(&[("PARALLAX_PROOF_DIR", self.0.to_str().unwrap())]).await
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Person<'a> {
    browser: Browser<'a>,
    id: i64,
    token: String,
}

async fn person<'a>(app: &'a TestApp, name: &str) -> Person<'a> {
    let mut browser = app.browser();
    browser.sign_in(name, &format!("{name}@example.test")).await;
    let token = browser.pair("laptop").await;
    let id = user_id(app, &name.to_lowercase()).await;
    Person { browser, id, token }
}

/// Turns checks on, and dates that back so that time already in the table counts.
async fn on(app: &TestApp, p: &Person<'_>) {
    let res = app.api(Method::PUT, "/api/v1/proof", Some(json!({ "on": true })), Some(&p.token)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    app.exec(&format!("UPDATE users SET proof_since = {} WHERE id = {}", now() - 30.0 * DAY, p.id)).await;
}

/// Counted time on the person's computer, without a project so that no signal about output joins in.
async fn counted(app: &TestApp, p: &Person<'_>, start: f64, end: f64) {
    app.exec(&format!(
        "INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule)
         SELECT id, user_id, {start}, {end}, NULL, 'editing', 'v11' FROM devices WHERE user_id = {}",
        p.id
    ))
    .await;
}

/// A sample a minute with input in every second.
async fn input(app: &TestApp, p: &Person<'_>, start: f64, end: f64) {
    app.exec(&format!(
        "INSERT INTO events (device_id, seq, ts, kind, body)
         SELECT d.id, 1000000 + n, {start} + 60 * n, 'present', '{{\"input\":\"fffffffffffffff\"}}'::jsonb
         FROM devices d, generate_series(1, {}) n WHERE d.user_id = {}",
        ((end - start) / 60.0) as i64,
        p.id
    ))
    .await;
}

async fn look(app: &TestApp, user: i64, roll: u64) {
    proof::look(&app.st, user, now(), &mut move || roll).await.unwrap();
}

async fn requests(app: &TestApp, token: &str) -> Vec<Value> {
    let res = app.api(Method::GET, "/api/v1/proof", None, Some(token)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    res.json()["requests"].as_array().unwrap().clone()
}

fn png(text: &str) -> Vec<u8> {
    [b"\x89PNG\r\n\x1a\n".as_slice(), text.as_bytes()].concat()
}

async fn upload(app: &TestApp, token: &str, request: i64, at_ms: i64, bytes: Vec<u8>) -> Resp {
    let req = Request::put(format!("/api/v1/proof/{request}/pictures/{at_ms}"))
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(bytes))
        .unwrap();
    app.send(req).await
}

async fn send(app: &TestApp, token: &str, request: i64) -> Resp {
    app.api(Method::POST, &format!("/api/v1/proof/{request}/send"), None, Some(token)).await
}

/// One flagged request for five hours of nonstop input that ended an hour ago. Returns its id and first moment.
async fn flagged(app: &TestApp, p: &Person<'_>) -> (i64, i64) {
    let end = (now() - H).floor();
    counted(app, p, end - 5.0 * H, end).await;
    input(app, p, end - 5.0 * H, end).await;
    look(app, p.id, 1).await;
    let all = requests(app, &p.token).await;
    assert_eq!(all.len(), 1, "two signals on the same minutes ask once: {all:?}");
    let r = &all[0];
    assert_eq!((r["reason"].as_str(), r["status"].as_str()), (Some("unbroken_input"), Some("open")));
    let (start, stop) = (r["start_ms"].as_i64().unwrap(), r["end_ms"].as_i64().unwrap());
    assert_eq!(stop - start, 30 * 60_000);
    assert!(start >= ((end - 5.0 * H) * 1000.0) as i64 && stop <= (end * 1000.0) as i64);
    (r["id"].as_i64().unwrap(), start)
}

#[tokio::test]
async fn a_flagged_stretch_is_asked_for_sent_seen_by_staff_only_decided_and_forgotten() {
    let folder = Folder::new();
    let app = folder.app().await;
    let mut ada = person(&app, "Ada").await;
    let eve = person(&app, "Eve").await;
    let mut staff = person(&app, "Rev").await;
    accounts::grant(&app.st.pool, None, "rev", "reviewer", "test").await.unwrap();
    on(&app, &ada).await;
    let (id, start) = flagged(&app, &ada).await;
    let list = "/api/app/review/@ada/proof";
    let first = format!("/api/app/review/proof/{id}/pictures/{start}");

    let res = upload(&app, &ada.token, id, start, png("one")).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(upload(&app, &ada.token, id, start - 1, png("early")).await.status, StatusCode::BAD_REQUEST);
    assert_eq!(upload(&app, &ada.token, id, start + 10_000, b"<svg/>".to_vec()).await.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(upload(&app, &eve.token, id, start + 10_000, png("not mine")).await.status, StatusCode::NOT_FOUND);
    assert_eq!(send(&app, &eve.token, id).await.status, StatusCode::NOT_FOUND);
    assert_eq!(send(&app, &ada.token, id).await.status, StatusCode::CONFLICT, "one picture covers nothing");
    for k in 1..3 {
        assert_eq!(upload(&app, &ada.token, id, start + 10_000 * k, png("more")).await.status, StatusCode::OK);
    }

    // Uploaded but not sent: no reviewer can see it.
    let before = staff.browser.get(list).await.json();
    assert_eq!(before["requests"][0]["pictures"], json!([]));
    assert_eq!(staff.browser.get(&first).await.status, StatusCode::NOT_FOUND);

    let res = send(&app, &ada.token, id).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(upload(&app, &ada.token, id, start, png("changed")).await.status, StatusCode::CONFLICT);
    let after = staff.browser.get(list).await.json();
    assert_eq!(after["requests"][0]["status"], "sent");
    assert_eq!(after["requests"][0]["covered_secs"], 20);
    assert_eq!(after["requests"][0]["pictures"].as_array().unwrap().len(), 3);
    // A page asks for its pictures all at once.
    let cookies = staff.browser.jar.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
    let ask = || app.send(Request::get(&first).header(header::COOKIE, &cookies).body(Body::empty()).unwrap());
    let (a, b, c, d) = tokio::join!(ask(), ask(), ask(), ask());
    assert_eq!([a.status, b.status, c.status, d.status], [StatusCode::OK; 4], "{}", d.body);
    for _ in 0..2 {
        let picture = staff.browser.get(&first).await;
        assert_eq!(picture.status, StatusCode::OK);
        assert_eq!(picture.headers[header::CONTENT_TYPE], "image/png");
        assert!(picture.body.ends_with("one"));
    }
    let views = "SELECT count(*) FROM audit_log WHERE action = 'proof.view' AND target_user_id = $1";
    assert_eq!(app.count(views, ada.id).await, 1);

    // Ada is not staff, and a stranger is not signed in.
    assert_eq!(ada.browser.get(list).await.status, StatusCode::NOT_FOUND);
    assert_eq!(ada.browser.get(&first).await.status, StatusCode::NOT_FOUND);
    assert_eq!(app.browser().get(&first).await.status, StatusCode::UNAUTHORIZED);

    let decide = format!("/api/app/review/proof/{id}/decision");
    let csrf = staff.browser.get("/api/app/me").await.json()["csrf"].as_str().unwrap().to_string();
    let res = staff.browser.post(&decide, &[("csrf", "wrong"), ("decision", "ok")]).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN, "{}", res.body);
    let res = staff.browser.post(&decide, &[("csrf", &csrf), ("decision", "ok"), ("note", "Editor in every picture")]).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    // The longest note there can be still fits through.
    let long = "\u{1F4F7}".repeat(2000);
    let res = staff.browser.post(&decide, &[("csrf", &csrf), ("decision", "ok"), ("note", &long)]).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    staff.browser.post(&decide, &[("csrf", &csrf), ("decision", "ok"), ("note", "Editor in every picture")]).await;
    let mine = requests(&app, &ada.token).await;
    assert_eq!((mine[0]["status"].as_str(), mine[0]["note"].as_str()), (Some("ok"), Some("Editor in every picture")));
    let withdraw = format!("/api/v1/proof/{id}/pictures");
    assert_eq!(app.api(Method::DELETE, &withdraw, None, Some(&ada.token)).await.status, StatusCode::CONFLICT);
    let activity = ada.browser.get("/api/app/activity").await;
    assert!(activity.body.contains("A staff member looked at pictures you sent"), "{}", activity.body);
    assert!(!activity.body.contains("Editor in every picture"));

    // Kept for 30 days after the answer.
    proof::purge(&app.st, &folder.0, now()).await.unwrap();
    assert!(proof::file(&folder.0, id, start).is_file());
    app.exec("UPDATE proof_requests SET decided_at = now() - interval '31 days'").await;
    proof::purge(&app.st, &folder.0, now()).await.unwrap();
    assert!(!proof::folder(&folder.0, id).exists());
    assert_eq!(staff.browser.get(&first).await.status, StatusCode::NOT_FOUND);
    assert_eq!(requests(&app, &ada.token).await[0]["status"], "ok", "the answer stays");
    app.finish().await;
}

#[tokio::test]
async fn sent_pictures_can_be_taken_back_and_unsent_ones_run_out() {
    let folder = Folder::new();
    let app = folder.app().await;
    let ada = person(&app, "Ada").await;
    on(&app, &ada).await;
    let (id, start) = flagged(&app, &ada).await;
    for k in 0..2 {
        assert_eq!(upload(&app, &ada.token, id, start + 10_000 * k, png("x")).await.status, StatusCode::OK);
    }
    assert_eq!(send(&app, &ada.token, id).await.status, StatusCode::OK);
    let res = app.api(Method::DELETE, &format!("/api/v1/proof/{id}/pictures"), None, Some(&ada.token)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert!(!proof::folder(&folder.0, id).exists());
    assert_eq!(requests(&app, &ada.token).await[0]["status"], "open");

    assert_eq!(upload(&app, &ada.token, id, start, png("again")).await.status, StatusCode::OK);
    app.exec("UPDATE proof_requests SET due_ts = 1").await;
    assert_eq!(requests(&app, &ada.token).await[0]["status"], "missed");
    assert_eq!(upload(&app, &ada.token, id, start, png("late")).await.status, StatusCode::GONE);
    assert_eq!(send(&app, &ada.token, id).await.status, StatusCode::GONE);
    proof::purge(&app.st, &folder.0, now()).await.unwrap();
    assert!(!proof::folder(&folder.0, id).exists());
    app.finish().await;
}

#[tokio::test]
async fn a_deleted_account_leaves_no_pictures_behind() {
    let folder = Folder::new();
    let app = folder.app().await;
    let ada = person(&app, "Ada").await;
    on(&app, &ada).await;
    let (id, start) = flagged(&app, &ada).await;
    assert_eq!(upload(&app, &ada.token, id, start, png("x")).await.status, StatusCode::OK);
    accounts::delete(&app.st.pool, ada.id).await.unwrap();
    proof::purge(&app.st, &folder.0, now()).await.unwrap();
    assert!(!proof::folder(&folder.0, id).exists());
    app.finish().await;
}

#[tokio::test]
async fn a_random_check_is_drawn_once_a_day_from_recent_counted_time() {
    let folder = Folder::new();
    let app = folder.app().await;
    let ada = person(&app, "Ada").await;
    on(&app, &ada).await;
    counted(&app, &ada, now() - 40.0 * H, now() - 38.0 * H).await;
    // A roll of 0 draws a check and picks the first counted second.
    look(&app, ada.id, 0).await;
    look(&app, ada.id, 0).await;
    let all = requests(&app, &ada.token).await;
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0]["reason"], "random");
    assert_eq!(all[0]["why"], "a random check");
    app.finish().await;
}

#[tokio::test]
async fn nobody_is_asked_without_turning_checks_on() {
    let folder = Folder::new();
    let app = folder.app().await;
    let ada = person(&app, "Ada").await;
    let end = (now() - H).floor();
    counted(&app, &ada, end - 5.0 * H, end).await;
    input(&app, &ada, end - 5.0 * H, end).await;
    proof::tick(&app.st, now()).await.unwrap();
    look(&app, ada.id, 0).await;
    assert!(requests(&app, &ada.token).await.is_empty());

    // Turning them on asks only about time from then on.
    let res = app.api(Method::PUT, "/api/v1/proof", Some(json!({ "on": true })), Some(&ada.token)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    look(&app, ada.id, 0).await;
    assert!(requests(&app, &ada.token).await.is_empty());

    // Turning them off keeps what was already asked, so switching off and on does not clear it.
    app.exec(&format!("UPDATE users SET proof_since = {}, proof_drawn = NULL", now() - 30.0 * DAY)).await;
    proof::tick(&app.st, now() + 2.0 * H).await.unwrap();
    let asked = requests(&app, &ada.token).await.len();
    assert!(asked >= 1);
    app.api(Method::PUT, "/api/v1/proof", Some(json!({ "on": false })), Some(&ada.token)).await;
    look(&app, ada.id, 0).await;
    assert_eq!(requests(&app, &ada.token).await.len(), asked);
    app.finish().await;
}

#[tokio::test]
async fn pictures_stop_at_the_room_the_server_gives_them() {
    let folder = Folder::new();
    let app = TestApp::with(&[("PARALLAX_PROOF_DIR", folder.0.to_str().unwrap()), ("PARALLAX_PROOF_MAX_BYTES", "20")]).await;
    let ada = person(&app, "Ada").await;
    on(&app, &ada).await;
    let (id, start) = flagged(&app, &ada).await;
    assert_eq!(upload(&app, &ada.token, id, start, png("0123456789")).await.status, StatusCode::OK);
    let full = upload(&app, &ada.token, id, start + 10_000, png("0123456789")).await;
    assert_eq!(full.status, StatusCode::INSUFFICIENT_STORAGE, "{}", full.body);
    app.finish().await;
}

#[tokio::test]
async fn a_server_without_a_folder_for_pictures_has_none_of_this() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    for (method, path, body) in [
        (Method::GET, "/api/v1/proof", None),
        (Method::PUT, "/api/v1/proof", Some(json!({ "on": true }))),
        (Method::POST, "/api/v1/proof/1/send", None),
    ] {
        let res = app.api(method, path, body, Some(&ada.token)).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{path}: {}", res.body);
    }
    assert_eq!(upload(&app, &ada.token, 1, 1, png("x")).await.status, StatusCode::NOT_FOUND);
    proof::tick(&app.st, now()).await.unwrap();
    app.finish().await;
}

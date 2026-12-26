mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use chrono::{DateTime, Utc};
use common::{user_id, Browser, Resp, TestApp};
use parallax_server::webhooks;
use serde_json::{json, Value};

/// Sends a JSON POST as the browser, with its cookies and the given Origin.
async fn json_post(b: &Browser<'_>, path: &str, body: Value, origin: &str) -> Resp {
    let cookie = b.jar.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
    let mut req = Request::post(path).header(header::CONTENT_TYPE, "application/json").header(header::ORIGIN, origin);
    if !cookie.is_empty() {
        req = req.header(header::COOKIE, cookie);
    }
    b.app.send(req.body(Body::from(body.to_string())).unwrap()).await
}

async fn csrf_of(b: &mut Browser<'_>) -> String {
    b.get("/api/app/me").await.json()["csrf"].as_str().unwrap().to_string()
}

/// An endpoint written straight to the table, for tests that need one without a DNS lookup at registration.
async fn insert_endpoint(app: &TestApp, user: i64, url: &str, host: &str, events: &[&str], secret: &str) -> i64 {
    let events: Vec<String> = events.iter().map(|e| e.to_string()).collect();
    let c = app.st.pool.get().await.unwrap();
    c.query_one(
        "INSERT INTO webhook_endpoints (user_id, url, host, events, secret) VALUES ($1, $2, $3, $4, $5) RETURNING id",
        &[&user, &url, &host, &events, &secret],
    )
    .await
    .unwrap()
    .get(0)
}

async fn deliveries(app: &TestApp, endpoint: i64) -> Vec<(String, String, i32, Value)> {
    let c = app.st.pool.get().await.unwrap();
    c.query(
        "SELECT event, state, attempts, payload FROM webhook_deliveries WHERE endpoint_id = $1 ORDER BY id",
        &[&endpoint],
    )
    .await
    .unwrap()
    .iter()
    .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3)))
    .collect()
}

async fn audit_details(app: &TestApp, action: &str) -> Vec<String> {
    let c = app.st.pool.get().await.unwrap();
    c.query("SELECT detail::text FROM audit_log WHERE action = $1 ORDER BY id", &[&action])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

#[tokio::test]
async fn creation_refuses_unsafe_targets_and_stores_nothing() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let ada_id = user_id(&app, "ada").await;
    let csrf = csrf_of(&mut ada).await;
    let origin = app.url.clone();

    let cases = [
        ("http://hooks.example.com/x", "Use an https:// URL."),
        ("https://user:pw@hooks.example.com/x", "Remove the user name"),
        ("https://hooks.example.com:8443/x", "Use the default HTTPS port"),
        ("https://127.0.0.1/x", "Use a host name, not an IP address."),
        ("https://[::1]/x", "Use a host name, not an IP address."),
        ("https://localhost/x", "Use a public domain name"),
        ("https://intranet/x", "Use a public domain name"),
        ("https://hooks.example.com/x#top", "Enter a full URL"),
    ];
    for (target, message) in cases {
        let res = json_post(&ada, "/api/app/webhooks", json!({ "url": target, "events": ["day.summary"], "csrf": csrf }), &origin).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{target}: {}", res.body);
        assert!(res.body.contains(message), "{target}: {}", res.body);
    }

    let unknown = json_post(&ada, "/api/app/webhooks", json!({ "url": "https://hooks.example.com/x", "events": ["session.created"], "csrf": csrf }), &origin).await;
    assert_eq!(unknown.status, StatusCode::BAD_REQUEST);
    let none = json_post(&ada, "/api/app/webhooks", json!({ "url": "https://hooks.example.com/x", "events": [], "csrf": csrf }), &origin).await;
    assert_eq!(none.status, StatusCode::BAD_REQUEST);
    let stale = json_post(&ada, "/api/app/webhooks", json!({ "url": "https://hooks.example.com/x", "events": ["day.summary"], "csrf": "nope" }), &origin).await;
    assert_eq!(stale.status, StatusCode::FORBIDDEN);
    let foreign = json_post(&ada, "/api/app/webhooks", json!({ "url": "https://hooks.example.com/x", "events": ["day.summary"], "csrf": csrf }), "https://evil.example").await;
    assert_eq!(foreign.status, StatusCode::FORBIDDEN);

    let anon = app.browser();
    let signed_out = json_post(&anon, "/api/app/webhooks", json!({ "url": "https://hooks.example.com/x", "events": ["day.summary"], "csrf": csrf }), &origin).await;
    assert_eq!(signed_out.status, StatusCode::UNAUTHORIZED);

    assert_eq!(app.count("SELECT count(*) FROM webhook_endpoints WHERE user_id = $1", ada_id).await, 0);
    app.finish().await;
}

#[tokio::test]
async fn the_list_never_shows_secrets_and_the_cap_is_three() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let ada_id = user_id(&app, "ada").await;
    for n in 0..3 {
        insert_endpoint(&app, ada_id, &format!("https://hooks{n}.example.test/x"), &format!("hooks{n}.example.test"), &["day.summary"], "whsec_LEAKCHECK").await;
    }

    let list = ada.get("/api/app/webhooks").await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    assert!(!list.body.contains("whsec_") && !list.body.contains("LEAKCHECK"), "{}", list.body);
    assert_eq!(list.json()["endpoints"].as_array().unwrap().len(), 3);
    assert_eq!(list.json()["limit"], 3);

    let csrf = csrf_of(&mut ada).await;
    let full = json_post(&ada, "/api/app/webhooks", json!({ "url": "https://hooks.example.test/x", "events": ["day.summary"], "csrf": csrf }), &app.url).await;
    assert_eq!(full.status, StatusCode::CONFLICT, "{}", full.body);
    assert!(full.body.contains("up to 3 webhooks"), "{}", full.body);
    app.finish().await;
}

#[tokio::test]
async fn delete_is_owned_and_audited_without_the_url_or_secret() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let mut bea = app.browser();
    bea.sign_in("Bea", "bea@example.test").await;
    let ada_id = user_id(&app, "ada").await;
    let id = insert_endpoint(&app, ada_id, "https://hooks.example.test/private-path?key=abc", "hooks.example.test", &["day.summary"], "whsec_DELETECHECK").await;

    let csrf_bea = csrf_of(&mut bea).await;
    let other = json_post(&bea, "/api/app/webhooks/delete", json!({ "id": id, "csrf": csrf_bea }), &app.url).await;
    assert_eq!(other.status, StatusCode::NOT_FOUND);
    assert_eq!(app.count("SELECT count(*) FROM webhook_endpoints WHERE user_id = $1", ada_id).await, 1);

    let csrf = csrf_of(&mut ada).await;
    let gone = json_post(&ada, "/api/app/webhooks/delete", json!({ "id": id, "csrf": csrf }), &app.url).await;
    assert_eq!(gone.status, StatusCode::OK, "{}", gone.body);
    assert_eq!(app.count("SELECT count(*) FROM webhook_endpoints WHERE user_id = $1", ada_id).await, 0);

    let audit = audit_details(&app, "webhook.delete").await;
    assert_eq!(audit.len(), 1);
    assert!(audit[0].contains("hooks.example.test"), "{}", audit[0]);
    assert!(!audit[0].contains("https") && !audit[0].contains("private-path") && !audit[0].contains("DELETECHECK"), "{}", audit[0]);
    app.finish().await;
}

#[tokio::test]
async fn a_connected_computer_queues_only_the_events_an_endpoint_asked_for() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let ada_id = user_id(&app, "ada").await;
    let wants_connects = insert_endpoint(&app, ada_id, "https://hooks.example.test/connects", "hooks.example.test", &["device.connected"], "whsec_CONNECTS").await;
    let wants_summary = insert_endpoint(&app, ada_id, "https://summary.example.test/x", "summary.example.test", &["day.summary"], "whsec_SUMMARY").await;

    ada.pair("ada-laptop").await;

    let connects = deliveries(&app, wants_connects).await;
    assert_eq!(connects.len(), 1, "{connects:?}");
    let (event, state, attempts, payload) = &connects[0];
    assert_eq!(event, "device.connected");
    assert_eq!(state, "pending");
    assert_eq!(*attempts, 0);
    assert_eq!(payload["event"], "device.connected");
    assert_eq!(payload["data"]["device"]["name"], "ada-laptop");
    assert!(payload["created_at"].as_str().unwrap().ends_with('Z'));
    let body = payload.to_string();
    assert!(!body.contains("CONNECTS") && !body.contains("hooks.example.test"), "{body}");
    assert!(deliveries(&app, wants_summary).await.is_empty());
    app.finish().await;
}

#[tokio::test]
async fn an_automatic_retirement_queues_device_retired() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let ada_id = user_id(&app, "ada").await;
    let endpoint = insert_endpoint(&app, ada_id, "https://hooks.example.test/retired", "hooks.example.test", &["device.retired"], "whsec_RETIRED").await;

    // The 26th computer goes over the 25-device limit, so the oldest one is retired.
    for n in 0..26 {
        ada.pair(&format!("ada-{n:02}")).await;
    }

    let retired = deliveries(&app, endpoint).await;
    assert_eq!(retired.len(), 1, "{retired:?}");
    assert_eq!(retired[0].0, "device.retired");
    assert_eq!(retired[0].3["data"]["device"]["name"], "ada-00");
    app.finish().await;
}

#[tokio::test]
async fn a_switched_off_endpoint_gets_nothing_new_and_a_test_is_queued_only_for_a_live_one() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let ada_id = user_id(&app, "ada").await;
    let live = insert_endpoint(&app, ada_id, "https://hooks.example.test/live", "hooks.example.test", &["device.connected"], "whsec_LIVE").await;
    let off = insert_endpoint(&app, ada_id, "https://off.example.test/x", "off.example.test", &["device.connected"], "whsec_OFF").await;
    app.exec(&format!("UPDATE webhook_endpoints SET disabled_at = now(), disabled_reason = 'too many failed deliveries' WHERE id = {off}")).await;
    let csrf = csrf_of(&mut ada).await;

    let test_live = json_post(&ada, "/api/app/webhooks/test", json!({ "id": live, "csrf": csrf }), &app.url).await;
    assert_eq!(test_live.status, StatusCode::ACCEPTED, "{}", test_live.body);
    let queued = deliveries(&app, live).await;
    assert_eq!(queued.len(), 1);
    assert_eq!(queued[0].0, "webhook.test");

    let test_off = json_post(&ada, "/api/app/webhooks/test", json!({ "id": off, "csrf": csrf }), &app.url).await;
    assert_eq!(test_off.status, StatusCode::CONFLICT, "{}", test_off.body);
    assert!(deliveries(&app, off).await.is_empty());

    // A switched-off endpoint is skipped by device events too.
    ada.pair("ada-laptop").await;
    assert!(deliveries(&app, off).await.is_empty());
    assert_eq!(deliveries(&app, live).await.len(), 2);
    app.finish().await;
}

#[tokio::test]
async fn a_banned_account_is_never_sent_to() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let ada_id = user_id(&app, "ada").await;
    // Addressed to a private IP. If a send were attempted, the row would leave 'pending' with an attempt counted.
    let endpoint = insert_endpoint(&app, ada_id, "https://127.0.0.1/hook", "127.0.0.1", &["device.connected"], "whsec_BANNED").await;
    app.exec(&format!(
        "INSERT INTO webhook_deliveries (endpoint_id, event, payload) VALUES ({endpoint}, 'device.connected', '{{\"event\":\"device.connected\"}}')"
    ))
    .await;
    app.exec(&format!("UPDATE users SET trust = 'banned' WHERE id = {ada_id}")).await;

    assert_eq!(webhooks::deliver_due(&app.st).await.unwrap(), 0);
    let rows = deliveries(&app, endpoint).await;
    assert_eq!(rows[0].1, "pending");
    assert_eq!(rows[0].2, 0);
    app.finish().await;
}

#[tokio::test]
async fn a_target_that_turns_out_private_fails_and_switches_its_endpoint_off() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let ada_id = user_id(&app, "ada").await;
    // Registration refuses IP literals, so this row exists only because it was written directly. Delivery must still refuse
    // it, count each refusal, and switch the endpoint off. (The DNS path to 'not-public' is covered by outbound.rs tests.)
    let endpoint = insert_endpoint(&app, ada_id, "https://127.0.0.1/hook", "127.0.0.1", &["device.connected"], "whsec_PRIVATE").await;
    for _ in 0..10 {
        app.exec(&format!(
            "INSERT INTO webhook_deliveries (endpoint_id, event, payload) VALUES ({endpoint}, 'device.connected', '{{\"event\":\"device.connected\"}}')"
        ))
        .await;
    }

    assert_eq!(webhooks::deliver_due(&app.st).await.unwrap(), 10);

    let rows = deliveries(&app, endpoint).await;
    assert!(rows.iter().all(|r| r.1 == "failed" && r.2 == 1), "{rows:?}");
    let c = app.st.pool.get().await.unwrap();
    let r = c
        .query_one(
            "SELECT failure_streak, disabled_at IS NOT NULL, disabled_reason,
                    (SELECT count(*) FROM webhook_deliveries WHERE endpoint_id = $1 AND last_error = 'ip-literal')
             FROM webhook_endpoints WHERE id = $1",
            &[&endpoint],
        )
        .await
        .unwrap();
    assert_eq!(r.get::<_, i32>(0), 10);
    assert!(r.get::<_, bool>(1));
    assert_eq!(r.get::<_, Option<String>>(2).as_deref(), Some("too many failed deliveries"));
    assert_eq!(r.get::<_, i64>(3), 10);
    drop(c);

    // Once off, the endpoint takes no more events and claims nothing.
    assert_eq!(webhooks::deliver_due(&app.st).await.unwrap(), 0);
    ada.pair("ada-laptop").await;
    assert_eq!(deliveries(&app, endpoint).await.len(), 10);
    app.finish().await;
}

#[tokio::test]
async fn the_day_summary_is_sent_once_after_the_local_morning_and_keeps_agent_time_apart() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let ada_id = user_id(&app, "ada").await;
    let endpoint = insert_endpoint(&app, ada_id, "https://hooks.example.test/summary", "hooks.example.test", &["day.summary"], "whsec_SUMMARY").await;
    app.exec(&format!(
        "INSERT INTO user_days (user_id, day, project, class, seconds) VALUES
            ({ada_id}, '2027-01-01', 'ada/site', 'focus', 3600),
            ({ada_id}, '2027-01-01', 'ada/site', 'agent', 1800)"
    ))
    .await;

    let early: DateTime<Utc> = "2027-01-02T05:00:00Z".parse().unwrap();
    assert_eq!(webhooks::day_summaries(&app.st, early).await.unwrap(), 0, "before the local morning");

    let morning: DateTime<Utc> = "2027-01-02T07:00:00Z".parse().unwrap();
    assert_eq!(webhooks::day_summaries(&app.st, morning).await.unwrap(), 1);
    assert_eq!(webhooks::day_summaries(&app.st, morning).await.unwrap(), 0, "one summary per day");

    let rows = deliveries(&app, endpoint).await;
    assert_eq!(rows.len(), 1, "{rows:?}");
    let data = &rows[0].3["data"];
    assert_eq!(rows[0].3["event"], "day.summary");
    assert_eq!(data["date"], "2027-01-01");
    assert_eq!(data["counted_seconds"], 3600, "agent runtime is not added to counted time");
    assert_eq!(data["agent_seconds"], 1800);
    app.finish().await;
}

#[tokio::test]
async fn a_day_summary_follows_the_owners_timezone() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let ada_id = user_id(&app, "ada").await;
    app.exec(&format!("UPDATE users SET timezone = 'America/New_York' WHERE id = {ada_id}")).await;
    let endpoint = insert_endpoint(&app, ada_id, "https://hooks.example.test/tz", "hooks.example.test", &["day.summary"], "whsec_TZ").await;
    // 09:00 UTC on Jan 2 is 04:00 on Jan 2 in New York: not yet morning, so yesterday (Jan 1) isn't sent.
    let before: DateTime<Utc> = "2027-01-02T09:00:00Z".parse().unwrap();
    assert_eq!(webhooks::day_summaries(&app.st, before).await.unwrap(), 0);
    // 11:30 UTC is 06:30 in New York.
    let after: DateTime<Utc> = "2027-01-02T11:30:00Z".parse().unwrap();
    assert_eq!(webhooks::day_summaries(&app.st, after).await.unwrap(), 1);
    assert_eq!(deliveries(&app, endpoint).await[0].3["data"]["date"], "2027-01-01");
    app.finish().await;
}

#[tokio::test]
async fn unlinking_a_computer_queues_device_retired_once() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    ada.pair("ada-laptop").await;
    let ada_id = user_id(&app, "ada").await;
    let device: i64 = app.st.pool.get().await.unwrap().query_one("SELECT id FROM devices WHERE user_id = $1", &[&ada_id]).await.unwrap().get(0);
    let endpoint = insert_endpoint(&app, ada_id, "https://hooks.example.test/unlinked", "hooks.example.test", &["device.retired"], "whsec_UNLINK").await;
    let csrf = csrf_of(&mut ada).await;

    for _ in 0..2 {
        let res = ada.post("/api/app/devices/unlink", &[("csrf", &csrf), ("device_id", &device.to_string())]).await;
        assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    }
    let queued = deliveries(&app, endpoint).await;
    assert_eq!(queued.len(), 1, "signing out a signed-out computer says nothing new");
    assert_eq!(queued[0].0, "device.retired");
    app.finish().await;
}

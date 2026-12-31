mod common;

use axum::http::{header, Method, StatusCode};
use common::TestApp;
use parallax_server::{accounts, limits::Bucket};
use serde_json::json;

fn exhaust(app: &TestApp, bucket: Bucket, key: &str) {
    for _ in 0..10_000 {
        if app.st.limits.check(bucket, key).is_err() {
            return;
        }
    }
    panic!("bucket {bucket:?} did not reach its limit");
}

#[tokio::test]
async fn web_api_and_public_routers_reject_before_handler_work() {
    let app = TestApp::new().await;
    let ip = "127.0.0.1"; // The peer supplied by the test router.

    exhaust(&app, Bucket::Web, ip);
    let web = app.browser().get("/settings").await;
    assert_eq!(web.status, StatusCode::TOO_MANY_REQUESTS, "the web throttle must run before session loading");

    exhaust(&app, Bucket::ApiRouter, ip);
    let api = app.api(Method::GET, "/api/v1/users/missing/stats?api_key=untrusted", None, None).await;
    assert_eq!(api.status, StatusCode::TOO_MANY_REQUESTS, "the API throttle must run before credential lookup");

    exhaust(&app, Bucket::Public, ip);
    let public = app.api(Method::GET, "/healthz", None, None).await;
    assert_eq!(public.status, StatusCode::TOO_MANY_REQUESTS, "the public router should apply its cheap per-IP throttle");

    app.finish().await;
}

#[tokio::test]
async fn invalid_keys_share_an_ip_limit_and_valid_keys_use_user_identity() {
    let app = TestApp::new().await;
    for i in 0..10 {
        let response = app
            .api(Method::GET, &format!("/api/v1/users/missing/stats?api_key=invalid-{i}"), None, None)
            .await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "invalid key {i} should not yet be throttled");
    }
    let failed_auth = app
        .api(Method::GET, "/api/v1/users/missing/stats?api_key=another-invalid-key", None, None)
        .await;
    assert_eq!(failed_auth.status, StatusCode::TOO_MANY_REQUESTS, "rotating keys must share the failed-auth IP bucket");

    let c = app.st.pool.get().await.unwrap();
    let user_id: i64 = c.query_one("INSERT INTO users (hca_sub, username) VALUES ('rate-limit-user', 'rate-limit-user') RETURNING id", &[]).await.unwrap().get(0);
    drop(c);
    let key = accounts::new_editor_key(&app.st, user_id).await.unwrap();

    exhaust(&app, Bucket::ApiKey, &user_id.to_string());
    let keyed_api = app
        .api(Method::GET, "/api/v1/users/rate-limit-user/stats", None, Some(&key))
        .await;
    assert_eq!(keyed_api.status, StatusCode::TOO_MANY_REQUESTS, "different credentials for one account share its key bucket");

    exhaust(&app, Bucket::Heartbeats, &user_id.to_string());
    let heartbeat = app
        .api(Method::POST, "/api/v1/users/current/heartbeats", Some(json!({ "time": 1_780_272_000.0 })), Some(&key))
        .await;
    assert_eq!(heartbeat.status, StatusCode::TOO_MANY_REQUESTS, "heartbeat limiting must use the validated user id");

    app.finish().await;
}

#[tokio::test]
async fn public_read_filters_and_date_windows_are_bounded() {
    const DAY: f64 = 86_400.0;
    const JUNE_2026: f64 = 1_780_272_000.0;
    let app = TestApp::new().await;
    let c = app.st.pool.get().await.unwrap();
    let user_id: i64 = c.query_one("INSERT INTO users (hca_sub, username) VALUES ('bounded-read-user', 'bounded-read-user') RETURNING id", &[]).await.unwrap().get(0);
    let device_id: i64 = c.query_one(
        "INSERT INTO devices (user_id, token_hash, name, os) VALUES ($1, 'bounded-read-device', 'test', 'linux') RETURNING id",
        &[&user_id],
    ).await.unwrap().get(0);
    for (offset, seconds) in [(60.0, 30.0), (400.0 * DAY, 60.0)] {
        c.execute(
            "INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule) VALUES ($1, $2, $3, $4, 'org/app', 'editing', 'credit_v5')",
            &[&device_id, &user_id, &(JUNE_2026 + offset), &(JUNE_2026 + offset + seconds)],
        ).await.unwrap();
    }
    drop(c);

    let too_many = (0..51).map(|i| format!("p{i}")).collect::<Vec<_>>().join(",");
    let many_filter = app.api(Method::GET, &format!("/api/v1/users/bounded-read-user/stats?filter_by_project={too_many}"), None, None).await;
    assert_eq!(many_filter.status, StatusCode::BAD_REQUEST);
    let long_value = "x".repeat(201);
    let long_filter = app.api(Method::GET, &format!("/api/v1/users/bounded-read-user/stats?filter_by_project={long_value}"), None, None).await;
    assert_eq!(long_filter.status, StatusCode::BAD_REQUEST);
    let many_projects = app.api(Method::GET, &format!("/api/v1/users/bounded-read-user/projects/details?projects={too_many}"), None, None).await;
    assert_eq!(many_projects.status, StatusCode::BAD_REQUEST);
    let repeated = std::iter::repeat("org/app").take(80).collect::<Vec<_>>().join(",");
    let duplicates = app.api(Method::GET, &format!("/api/v1/users/bounded-read-user/stats?filter_by_project={repeated}"), None, None).await;
    assert_eq!(duplicates.status, StatusCode::OK, "duplicate names count as one distinct filter value");

    let stats = app.api(
        Method::GET,
        "/api/v1/users/bounded-read-user/stats?start_date=2020-01-01&end_date=2027-07-07&total_seconds=true",
        None,
        None,
    ).await;
    assert_eq!(stats.status, StatusCode::OK, "{}", stats.body);
    assert_eq!(stats.json()["total_seconds"], 60, "the long request only includes the most recent 366 days");

    let key = accounts::new_editor_key(&app.st, user_id).await.unwrap();
    let spans = app.api(
        Method::GET,
        "/api/v1/users/bounded-read-user/spans?start_date=2020-01-01&end_date=2027-07-07",
        None,
        Some(&key),
    ).await;
    assert_eq!(spans.status, StatusCode::OK, "{}", spans.body);
    assert_eq!(spans.json()["spans"].as_array().unwrap().len(), 1, "the public spans window is also capped");

    let heartbeat_spans = app.api(
        Method::GET,
        "/api/v1/users/bounded-read-user/heartbeats/spans?start_date=2020-01-01&end_date=2027-07-07",
        None,
        Some(&key),
    ).await;
    assert_eq!(heartbeat_spans.status, StatusCode::OK, "{}", heartbeat_spans.body);
    assert_eq!(heartbeat_spans.json()["spans"].as_array().unwrap().len(), 1, "the owner-only spans API uses the same window cap");

    app.finish().await;
}

#[tokio::test]
async fn one_programs_server_can_use_what_its_key_allows_and_is_told_when_to_come_back() {
    let app = TestApp::new().await;
    let games = common::review::program(&app, "games").await;
    common::review::person(&app, "Ada").await;
    let path = "/api/v1/users/ada/stats?features=";
    for i in 0..300 {
        let res = app.api(Method::GET, path, None, Some(&games.key)).await;
        assert_eq!(res.status, StatusCode::OK, "{i}: {}", res.body);
    }

    // A request comes back every 50 ms, which a busy machine can take to send the next one.
    app.st.limits.stop_clock();
    // The only key of this database.
    exhaust(&app, Bucket::Program, "1");
    let res = app.api(Method::GET, "/api/v1/program/submissions", None, Some(&games.key)).await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS, "{}", res.body);
    assert!(res.headers.contains_key(header::RETRY_AFTER), "{:?}", res.headers);
    app.finish().await;
}

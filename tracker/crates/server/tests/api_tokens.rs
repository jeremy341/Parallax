mod common;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use common::{user_id, Browser, Resp, TestApp};
use parallax_server::limits::Bucket;
use parallax_server::accounts;
use serde_json::{json, Value};

/// A form-free JSON POST as the settings page sends it: the session cookie, the origin, and a csrf field in the body.
async fn post_json(b: &Browser<'_>, endpoint: &str, body: Value, origin: &str) -> Resp {
    let cookie = b.jar.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
    b.app
        .send(
            Request::post(endpoint)
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, cookie)
                .header(header::ORIGIN, origin)
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
}

async fn csrf_of(b: &mut Browser<'_>) -> String {
    b.get("/api/app/me").await.json()["csrf"].as_str().unwrap().to_owned()
}

async fn create(app: &TestApp, b: &mut Browser<'_>, name: &str, days: Value) -> Resp {
    let csrf = csrf_of(b).await;
    post_json(b, "/api/app/tokens", json!({ "name": name, "expires_in_days": days, "csrf": csrf }), &app.url).await
}

/// Creates a token and returns its secret, which the create response shows once.
async fn token(app: &TestApp, b: &mut Browser<'_>, name: &str) -> String {
    let made = create(app, b, name, Value::Null).await;
    assert_eq!(made.status, StatusCode::OK, "{}", made.body);
    made.json()["token"].as_str().unwrap().to_owned()
}

fn bearer(method: Method, path: &str, secret: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(path)
        .header(header::USER_AGENT, "parallaxd/9.9.9")
        .header(header::AUTHORIZATION, format!("Bearer {secret}"))
        .body(Body::empty())
        .unwrap()
}

async fn get_with(app: &TestApp, path: &str, secret: &str) -> Resp {
    app.send(bearer(Method::GET, path, secret)).await
}

async fn audit_actions(app: &TestApp) -> Vec<String> {
    let c = app.st.pool.get().await.unwrap();
    c.query("SELECT action FROM audit_log WHERE action LIKE 'api_token.%' ORDER BY id", &[])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

async fn exec_sql(app: &TestApp, sql: &str) {
    app.exec(sql).await;
}

#[tokio::test]
async fn tokens_are_shown_once_hashed_and_audited_without_the_secret() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;

    let made = create(&app, &mut ada, "laptop scripts", Value::Null).await;
    assert_eq!(made.status, StatusCode::OK, "{}", made.body);
    assert_eq!(made.headers[header::CACHE_CONTROL], "no-store");
    let made = made.json();
    let secret = made["token"].as_str().unwrap().to_owned();
    assert!(secret.starts_with("pat_") && secret.len() == 47, "{secret}");
    assert_eq!(made["prefix"], &secret[..12]);
    assert_eq!(made["expires_at"], Value::Null);

    let list = ada.get("/api/app/tokens").await;
    assert_eq!(list.status, StatusCode::OK);
    assert_eq!(list.headers[header::CACHE_CONTROL], "no-store");
    assert!(!list.body.contains(&secret), "the list never repeats the secret");
    let rows = list.json();
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert_eq!(rows[0]["name"], "laptop scripts");
    assert_eq!(rows[0]["prefix"], &secret[..12]);
    assert_eq!(rows[0]["last_used_at"], Value::Null);
    assert_eq!(rows[0]["expired"], false);
    assert!(rows[0].get("token").is_none() && rows[0].get("token_hash").is_none());

    let c = app.st.pool.get().await.unwrap();
    let stored: i64 = c
        .query_one("SELECT count(*) FROM api_tokens WHERE token_hash = $1 OR prefix = $1 OR name = $1", &[&secret])
        .await
        .unwrap()
        .get(0);
    assert_eq!(stored, 0, "the secret itself is never stored");
    let logged: i64 = c
        .query_one("SELECT count(*) FROM audit_log WHERE detail::text LIKE '%' || $1 || '%'", &[&secret])
        .await
        .unwrap()
        .get(0);
    assert_eq!(logged, 0, "the secret is never logged");
    drop(c);
    assert_eq!(audit_actions(&app).await, ["api_token.create"]);

    let anon = app.browser().get("/api/app/tokens").await;
    assert_eq!(anon.status, StatusCode::UNAUTHORIZED);
    app.finish().await;
}

#[tokio::test]
async fn a_token_reads_its_owners_data_on_the_read_api() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let ada_id = user_id(&app, "ada").await;
    let secret = token(&app, &mut ada, "reader").await;

    let mine = get_with(&app, "/api/v1/users/my/stats?features=", &secret).await;
    assert_eq!(mine.status, StatusCode::OK, "{}", mine.body);
    assert_eq!(mine.json()["data"]["user_id"], ada_id.to_string());
    let by_name = get_with(&app, "/api/v1/users/ada/projects", &secret).await;
    assert_eq!(by_name.status, StatusCode::OK, "the owner may also name themselves: {}", by_name.body);

    let listed = ada.get("/api/app/tokens").await.json();
    assert!(listed[0]["last_used_at"].is_string(), "a use is recorded");
    app.finish().await;
}

#[tokio::test]
async fn a_token_never_reads_anyone_else_or_leaves_the_read_api() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let mut bea = app.browser();
    bea.sign_in("Bea", "bea@example.test").await;
    let ada_id = user_id(&app, "ada").await;
    let bea_id = user_id(&app, "bea").await;
    let ada_token = token(&app, &mut ada, "ada-reader").await;
    let bea_token = token(&app, &mut bea, "bea-reader").await;

    // Bea's public profile is readable by anyone; Ada's token must not read it.
    assert_eq!(app.api(Method::GET, "/api/v1/users/bea/stats?total_seconds=true", None, None).await.status, StatusCode::OK);
    assert_eq!(get_with(&app, "/api/v1/users/bea/stats?total_seconds=true", &ada_token).await.status, StatusCode::NOT_FOUND);
    assert_eq!(get_with(&app, &format!("/api/v1/users/{bea_id}/projects"), &ada_token).await.status, StatusCode::NOT_FOUND);
    assert_eq!(get_with(&app, "/api/v1/users/ada/stats?total_seconds=true", &bea_token).await.status, StatusCode::NOT_FOUND);
    assert_eq!(get_with(&app, &format!("/api/v1/users/{ada_id}/stats"), &bea_token).await.status, StatusCode::NOT_FOUND);

    // Everyone's leaderboard, the lookups that disclose contact details, and the spans endpoint stay closed.
    assert_eq!(get_with(&app, "/api/v1/leaderboard", &ada_token).await.status, StatusCode::FORBIDDEN);
    assert_eq!(get_with(&app, "/api/v1/leaderboard/weekly", &ada_token).await.status, StatusCode::FORBIDDEN);
    assert_eq!(get_with(&app, "/api/v1/users/lookup_email/bea@example.test", &ada_token).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(get_with(&app, "/api/v1/users/lookup_slack_uid/U0TEST", &ada_token).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(get_with(&app, "/api/v1/users/ada/spans", &ada_token).await.status, StatusCode::FORBIDDEN);

    // Writes: uploads, heartbeats and the POST-only routes do not take a token.
    let c = app.st.pool.get().await.unwrap();
    let before: i64 = c.query_one("SELECT count(*) FROM heartbeats WHERE user_id = $1", &[&ada_id]).await.unwrap().get(0);
    drop(c);
    let upload = app
        .api(Method::POST, "/api/v1/events", Some(json!({ "events": [] })), Some(&ada_token))
        .await;
    assert_eq!(upload.status, StatusCode::UNAUTHORIZED, "{}", upload.body);
    let beat = app
        .api(Method::POST, "/api/v1/users/current/heartbeats", Some(json!({ "time": 1_780_272_000.0, "entity": "x" })), Some(&ada_token))
        .await;
    assert_eq!(beat.status, StatusCode::UNAUTHORIZED, "{}", beat.body);
    let post_read = app
        .api(Method::POST, "/api/v1/users/my/stats", Some(json!({})), Some(&ada_token))
        .await;
    assert_eq!(post_read.status, StatusCode::METHOD_NOT_ALLOWED);
    let c = app.st.pool.get().await.unwrap();
    let after: i64 = c.query_one("SELECT count(*) FROM heartbeats WHERE user_id = $1", &[&ada_id]).await.unwrap().get(0);
    assert_eq!(before, after, "no heartbeat was stored");
    drop(c);

    // Person pages and settings are for a signed-in browser only; a bearer token signs no one in.
    assert_eq!(get_with(&app, "/api/app/me", &ada_token).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(get_with(&app, "/api/app/tokens", &ada_token).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(get_with(&app, "/api/app/dashboard", &ada_token).await.status, StatusCode::UNAUTHORIZED);
    let forged = app
        .send(
            Request::builder()
                .method(Method::POST)
                .uri("/api/app/tokens")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {ada_token}"))
                .header(header::ORIGIN, &app.url)
                .body(Body::from(json!({ "name": "escalated", "csrf": "x" }).to_string()))
                .unwrap(),
        )
        .await;
    assert_eq!(forged.status, StatusCode::UNAUTHORIZED, "a token cannot make another token");
    let revoke_by_token = app
        .send(
            Request::builder()
                .method(Method::POST)
                .uri("/api/app/tokens/revoke")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {ada_token}"))
                .header(header::ORIGIN, &app.url)
                .body(Body::from(json!({ "id": 1, "csrf": "x" }).to_string()))
                .unwrap(),
        )
        .await;
    assert_eq!(revoke_by_token.status, StatusCode::UNAUTHORIZED);
    assert_eq!(get_with(&app, "/settings", &ada_token).await.status, StatusCode::SEE_OTHER, "settings want a browser sign-in");

    // Staff and admin pages stay closed to a token even for an admin.
    exec_sql(&app, "UPDATE users SET role = 'admin' WHERE id = (SELECT id FROM users WHERE username = 'ada')").await;
    let admin = get_with(&app, "/admin", &ada_token).await;
    assert_eq!(admin.status, StatusCode::SEE_OTHER, "{}", admin.body);
    assert!(admin.location().starts_with("/auth/login"), "{}", admin.location());
    let review = get_with(&app, "/staff/review", &ada_token).await;
    assert!(review.location().starts_with("/auth/login"), "{}", review.location());
    assert_eq!(get_with(&app, "/api/app/review", &ada_token).await.status, StatusCode::UNAUTHORIZED);

    // Someone else's token cannot revoke Ada's.
    let ada_row = ada.get("/api/app/tokens").await.json();
    let ada_id_row = ada_row[0]["id"].as_i64().unwrap();
    let csrf = csrf_of(&mut bea).await;
    let stolen = post_json(&bea, "/api/app/tokens/revoke", json!({ "id": ada_id_row, "csrf": csrf }), &app.url).await;
    assert_eq!(stolen.status, StatusCode::NOT_FOUND, "{}", stolen.body);
    assert_eq!(get_with(&app, "/api/v1/users/my/stats?total_seconds=true", &ada_token).await.status, StatusCode::OK, "still live");

    app.finish().await;
}

#[tokio::test]
async fn a_token_in_a_url_is_not_honoured() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let secret = token(&app, &mut ada, "url").await;

    let in_query = app.api(Method::GET, &format!("/api/v1/users/my/stats?api_key={secret}"), None, None).await;
    assert_eq!(
        (in_query.status, in_query.json()),
        (StatusCode::NOT_FOUND, json!({ "error": "User not found" })),
        "a token in a query string reads nothing"
    );
    let c = app.st.pool.get().await.unwrap();
    let used: i64 = c.query_one("SELECT count(*) FROM api_tokens WHERE last_used_at IS NOT NULL", &[]).await.unwrap().get(0);
    assert_eq!(used, 0, "and is not counted as used");
    drop(c);
    app.finish().await;
}

#[tokio::test]
async fn revoked_expired_and_banned_tokens_stop_working_and_revocation_is_audited() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let ada_id = user_id(&app, "ada").await;

    let made = create(&app, &mut ada, "to revoke", Value::Null).await.json();
    let secret = made["token"].as_str().unwrap().to_owned();
    let id = made["id"].as_i64().unwrap();
    assert_eq!(get_with(&app, "/api/v1/users/my/stats?total_seconds=true", &secret).await.status, StatusCode::OK);

    let csrf = csrf_of(&mut ada).await;
    let revoked = post_json(&ada, "/api/app/tokens/revoke", json!({ "id": id, "csrf": csrf }), &app.url).await;
    assert_eq!(revoked.status, StatusCode::OK, "{}", revoked.body);
    assert_eq!(revoked.json(), json!({ "id": id, "revoked": true }));
    assert_eq!(get_with(&app, "/api/v1/users/my/stats", &secret).await.status, StatusCode::NOT_FOUND, "a revoked token reads nothing");
    assert_eq!(ada.get("/api/app/tokens").await.json(), json!([]));
    let again = post_json(&ada, "/api/app/tokens/revoke", json!({ "id": id, "csrf": csrf }), &app.url).await;
    assert_eq!(again.status, StatusCode::NOT_FOUND, "revoking twice is refused");

    // Expiry is optional. A token with an expiry works until it passes, and is listed as expired after.
    let timed = create(&app, &mut ada, "one day", json!(1)).await;
    assert_eq!(timed.status, StatusCode::OK, "{}", timed.body);
    let timed = timed.json();
    assert!(timed["expires_at"].is_string());
    let timed_secret = timed["token"].as_str().unwrap().to_owned();
    assert_eq!(get_with(&app, "/api/v1/users/my/stats", &timed_secret).await.status, StatusCode::OK);
    let c = app.st.pool.get().await.unwrap();
    c.execute("UPDATE api_tokens SET expires_at = now() - interval '1 minute' WHERE prefix = $1", &[&timed_secret[..12].to_string()])
        .await
        .unwrap();
    drop(c);
    assert_eq!(get_with(&app, "/api/v1/users/my/stats", &timed_secret).await.status, StatusCode::NOT_FOUND, "an expired token reads nothing");
    let listed = ada.get("/api/app/tokens").await.json();
    assert_eq!(listed[0]["expired"], true);

    // A banned account's tokens stop working, as its editor keys do, and come back when the ban lifts.
    let banned_secret = token(&app, &mut ada, "ban test").await;
    assert_eq!(get_with(&app, "/api/v1/users/my/stats", &banned_secret).await.status, StatusCode::OK);
    exec_sql(&app, &format!("UPDATE users SET trust = 'banned' WHERE id = {ada_id}")).await;
    assert_eq!(get_with(&app, "/api/v1/users/my/stats", &banned_secret).await.status, StatusCode::NOT_FOUND, "a banned account's token reads nothing");
    exec_sql(&app, &format!("UPDATE users SET trust = 'unscored' WHERE id = {ada_id}")).await;
    assert_eq!(get_with(&app, "/api/v1/users/my/stats", &banned_secret).await.status, StatusCode::OK, "lifting the ban restores it");

    assert_eq!(audit_actions(&app).await, ["api_token.create", "api_token.revoke", "api_token.create", "api_token.create"]);
    let c = app.st.pool.get().await.unwrap();
    let revoke_detail: Value = c
        .query_one("SELECT detail FROM audit_log WHERE action = 'api_token.revoke'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(revoke_detail["id"], id);
    assert!(!revoke_detail.to_string().contains(&secret), "the revoke record holds no secret");
    drop(c);
    app.finish().await;
}

#[tokio::test]
async fn active_tokens_are_capped_names_bounded_and_requests_checked() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;

    let bad_names = [String::new(), "   ".to_string(), "x".repeat(65), "tab\there".to_string()];
    for name in &bad_names {
        let r = create(&app, &mut ada, name, Value::Null).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{name:?}: {}", r.body);
    }
    for days in [json!(0), json!(366), json!(-1)] {
        let r = create(&app, &mut ada, "ok", days.clone()).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{days}: {}", r.body);
    }
    let longest = create(&app, &mut ada, &"n".repeat(64), Value::Null).await;
    assert_eq!(longest.status, StatusCode::OK, "64 characters is the limit: {}", longest.body);
    let mut ids = vec![longest.json()["id"].as_i64().unwrap()];

    let csrf = csrf_of(&mut ada).await;
    let wrong_csrf = post_json(&ada, "/api/app/tokens", json!({ "name": "forged", "csrf": "nope" }), &app.url).await;
    assert_eq!(wrong_csrf.status, StatusCode::FORBIDDEN);
    let other_origin = post_json(&ada, "/api/app/tokens", json!({ "name": "forged", "csrf": csrf }), "https://evil.example").await;
    assert_eq!(other_origin.status, StatusCode::FORBIDDEN, "a cross-origin POST is refused");
    let no_origin = {
        let cookie = ada.jar.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
        app.send(
            Request::post("/api/app/tokens")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, cookie)
                .body(Body::from(json!({ "name": "forged", "csrf": csrf }).to_string()))
                .unwrap(),
        )
        .await
    };
    assert_eq!(no_origin.status, StatusCode::FORBIDDEN);
    let unknown_field = post_json(&ada, "/api/app/tokens", json!({ "name": "x", "csrf": csrf, "scope": "write" }), &app.url).await;
    assert_eq!(unknown_field.status, StatusCode::UNPROCESSABLE_ENTITY, "unknown fields are refused, so a scope cannot be asked for");

    // Ten live tokens at most (the long-named one above is the first). An eleventh is refused until one is revoked or expires.
    for i in 0..9 {
        let r = create(&app, &mut ada, &format!("token {i}"), Value::Null).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        ids.push(r.json()["id"].as_i64().unwrap());
    }
    let full = create(&app, &mut ada, "one too many", Value::Null).await;
    assert_eq!(full.status, StatusCode::CONFLICT, "{}", full.body);
    assert_eq!(ada.get("/api/app/tokens").await.json().as_array().unwrap().len(), 10);

    let csrf = csrf_of(&mut ada).await;
    let freed = post_json(&ada, "/api/app/tokens/revoke", json!({ "id": ids[0], "csrf": csrf }), &app.url).await;
    assert_eq!(freed.status, StatusCode::OK);
    assert_eq!(create(&app, &mut ada, "replacement", Value::Null).await.status, StatusCode::OK, "a revoked slot is free again");

    exec_sql(&app, "UPDATE api_tokens SET expires_at = now() - interval '1 minute' WHERE name = 'token 1'").await;
    assert_eq!(create(&app, &mut ada, "after expiry", Value::Null).await.status, StatusCode::OK, "an expired token frees its slot");
    app.finish().await;
}

#[tokio::test]
async fn token_reads_share_the_owners_api_budget() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let ada_id = user_id(&app, "ada").await;
    let secret = token(&app, &mut ada, "budget").await;

    for _ in 0..10_000 {
        if app.st.limits.check(Bucket::ApiKey, &ada_id.to_string()).is_err() {
            break;
        }
    }
    let limited = get_with(&app, "/api/v1/users/my/stats", &secret).await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS, "a token draws on the same per-account read limit as an editor key");
    app.finish().await;
}

#[tokio::test]
async fn deleting_an_account_removes_its_tokens() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let ada_id = user_id(&app, "ada").await;
    let secret = token(&app, &mut ada, "doomed").await;
    assert_eq!(get_with(&app, "/api/v1/users/my/stats", &secret).await.status, StatusCode::OK);

    accounts::delete(&app.st.pool, ada_id).await.unwrap();
    let c = app.st.pool.get().await.unwrap();
    let left: i64 = c.query_one("SELECT count(*) FROM api_tokens", &[]).await.unwrap().get(0);
    assert_eq!(left, 0, "the tokens go with the account");
    drop(c);
    assert_eq!(get_with(&app, "/api/v1/users/my/stats", &secret).await.status, StatusCode::NOT_FOUND);
    app.finish().await;
}

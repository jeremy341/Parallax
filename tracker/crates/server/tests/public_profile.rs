mod common;

use axum::http::StatusCode;
use chrono::Utc;
use common::{upload, Chain, TestApp};
use parallax_server::util::now;

const DAY: f64 = 86_400.0;

/// The tests need PARALLAX_TEST_DATABASE_URL. Without it they print a note and pass without running.
fn database_configured() -> bool {
    if std::env::var("PARALLAX_TEST_DATABASE_URL").is_err() {
        println!("skipping public_profile tests: PARALLAX_TEST_DATABASE_URL is unset");
        return false;
    }
    true
}

/// Ada, in UTC, with one editing stretch yesterday. `public` sets her profile visibility.
async fn seed_ada(app: &TestApp, public: bool) {
    let mut ada = app.browser();
    ada.sign_in("Ada Lovelace", "ada@example.com").await;
    let flag = if public { "true" } else { "false" };
    app.exec(&format!("UPDATE users SET timezone = 'UTC', is_public = {flag} WHERE username = 'ada'")).await;
    let token = ada.pair("ada-laptop").await;
    let base = (now() / DAY).floor() * DAY - DAY;
    let mut c = Chain::default();
    c.editing("ada/site", base + 39_600.0, base + 43_200.0);
    assert_eq!(upload(app, &token, c.take()).await.status, StatusCode::OK);
}

#[tokio::test]
async fn a_private_user_is_not_found_to_a_stranger() {
    if !database_configured() {
        return;
    }
    let app = TestApp::new().await;
    seed_ada(&app, false).await;
    let mut stranger = app.browser();

    let profile = stranger.get("/api/app/profile?username=ada").await;
    assert_eq!(profile.status, StatusCode::NOT_FOUND, "{}", profile.body);
    assert_eq!(profile.json()["error"], "no such user");

    let project = stranger.get("/api/app/profile/project?username=ada&name=ada%2Fsite").await;
    assert_eq!(project.status, StatusCode::NOT_FOUND, "{}", project.body);
    assert_eq!(project.json()["error"], "no such user");
    app.finish().await;
}

#[tokio::test]
async fn a_public_user_gets_the_profile_shape() {
    if !database_configured() {
        return;
    }
    let app = TestApp::new().await;
    seed_ada(&app, true).await;
    let mut stranger = app.browser();

    let res = stranger.get("/api/app/profile?username=ada").await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let body = res.json();
    let mut keys: Vec<&str> = body.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(keys, ["all_time_counted_s", "classes", "days", "languages", "links", "projects", "shows", "streak_days", "today", "user", "week"]);

    assert_eq!(body["user"]["username"], "ada");
    assert_eq!(body["user"]["timezone"], "UTC");
    assert!(body["user"]["display_name"].is_null() || body["user"]["display_name"].is_string());
    assert!(body["streak_days"].is_u64());
    assert!(body["all_time_counted_s"].as_i64().unwrap() > 0, "{body}");

    let today = Utc::now().date_naive();
    assert_eq!(body["today"]["date"], today.to_string());
    assert!(body["today"]["counted_s"].is_i64() && body["today"]["agent_s"].is_i64());
    assert!(body["week"]["counted_s"].is_i64() && body["week"]["agent_s"].is_i64());

    let days = body["days"].as_array().unwrap();
    assert_eq!(days.len(), 30);
    assert_eq!(days[29]["date"], today.to_string());
    assert_eq!(days[0]["date"], today.checked_sub_days(chrono::Days::new(29)).unwrap().to_string());

    assert_eq!(body["projects"][0]["name"], "ada/site");
    assert!(body["projects"][0]["seconds"].as_i64().unwrap() > 0);
    assert!(body["classes"].as_array().unwrap().iter().any(|c| c["id"] == "editing"));
    assert!(body["languages"].is_array());
    app.finish().await;
}

#[tokio::test]
async fn a_public_project_gets_its_days_classes_and_first_seen() {
    if !database_configured() {
        return;
    }
    let app = TestApp::new().await;
    seed_ada(&app, true).await;
    let mut stranger = app.browser();

    let res = stranger.get("/api/app/profile/project?username=ada&name=ada%2Fsite").await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let body = res.json();
    let mut keys: Vec<&str> = body.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(keys, ["classes", "days", "first_seen", "languages", "last_seen", "name"]);
    assert_eq!(body["name"], "ada/site");
    assert!(body["first_seen"].is_string());
    assert!(body["last_seen"].is_string());
    assert_eq!(body["days"].as_array().unwrap().len(), 30);
    assert!(body["classes"].as_array().unwrap().iter().any(|c| c["id"] == "editing" && c["seconds"].as_i64().unwrap() > 0));

    let missing = stranger.get("/api/app/profile/project?username=ada&name=nope").await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND, "{}", missing.body);
    app.finish().await;
}

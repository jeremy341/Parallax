mod common;

use axum::http::{Method, StatusCode};
use common::review::{person, Person};
use common::TestApp;
use serde_json::{json, Value};

const DAY: i64 = 86_400;

/// Ada, public, in UTC: yesterday 600 s on `ada/game` and 300 s on the hidden `ada/secret`, both in Rust.
async fn seed(app: &TestApp, ada: &Person<'_>) -> String {
    let id = ada.id;
    let device: i64 = app.count("SELECT id FROM devices WHERE user_id = $1", id).await;
    let midnight = parallax_server::util::now() as i64 / DAY * DAY;
    let day = chrono::DateTime::from_timestamp(midnight - DAY, 0).unwrap().date_naive();
    app.exec(&format!("UPDATE users SET is_public = TRUE, timezone = 'UTC' WHERE id = {id}")).await;
    for (project, hidden, offset, seconds) in [("ada/game", false, 3600, 600), ("ada/secret", true, 7200, 300)] {
        let start = midnight - DAY + offset;
        app.exec(&format!(
            "INSERT INTO projects (user_id, id, hidden, first_seen, last_seen) VALUES ({id}, '{project}', {hidden}, {start}, {start});
             INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule)
             VALUES ({device}, {id}, {start}, {start} + {seconds}, '{project}', 'editing', 'parallax_1');
             INSERT INTO user_days (user_id, day, project, class, seconds) VALUES ({id}, '{day}', '{project}', 'editing', {seconds});
             INSERT INTO heartbeats (user_id, time, entity_hash, project, language)
             SELECT {id}, s, 'h' || s, '{project}', 'Rust' FROM generate_series({start}, {start} + {seconds} - 60, 60) s;
             INSERT INTO user_tool_days (user_id, day, project, harness, prompts) VALUES ({id}, '{day}', '{project}', 'claude-code', 2)"
        ))
        .await;
    }
    day.to_string()
}

async fn anyone(app: &TestApp, path: &str) -> (StatusCode, Value) {
    let res = app.api(Method::GET, path, None, None).await;
    (res.status, serde_json::from_str(&res.body).unwrap_or(Value::Null))
}

#[tokio::test]
async fn a_project_link_shows_only_that_project_and_stops_when_hidden() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut eve = person(&app, "Eve").await;
    let day = seed(&app, &ada).await;
    // A link works for a private profile.
    app.exec("UPDATE users SET is_public = FALSE WHERE username = 'ada'").await;

    assert_eq!(ada.send("/api/app/shares", json!({ "project": "ada/secret" })).await.status, StatusCode::CONFLICT);
    assert_eq!(eve.send("/api/app/shares", json!({ "project": "ada/game" })).await.status, StatusCode::NOT_FOUND);
    assert_eq!(ada.send("/api/app/shares", json!({ "project": "ada/game", "csrf": "no" })).await.status, StatusCode::FORBIDDEN);
    let made = ada.write("/api/app/shares", json!({ "project": "ada/game" })).await;
    let token = made["token"].as_str().unwrap().to_string();
    assert!(token.len() > 40 && made["url"].as_str().unwrap().ends_with(&format!("/share/?p={token}")), "{made}");
    assert_eq!(ada.write("/api/app/shares", json!({ "project": "ada/game" })).await["token"], token.as_str());

    let res = app.api(Method::GET, &format!("/api/app/share?p={token}"), None, None).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!((res.headers["x-robots-tag"].to_str().unwrap(), res.headers["cache-control"].to_str().unwrap()), ("noindex", "no-store"));
    let shown = res.json();
    let mut keys: Vec<&String> = shown.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(keys, ["counted_s", "days", "from", "languages", "last_active", "name", "to"]);
    assert_eq!((&shown["name"], &shown["counted_s"], &shown["last_active"]), (&json!("ada/game"), &json!(600.0), &json!(day)));
    assert_eq!(shown["days"], json!([{ "date": day, "counted_s": 600.0 }]));
    assert_eq!(shown["languages"], json!([{ "name": "Rust", "seconds": 600.0 }]));

    let renewed = ada.write("/api/app/shares", json!({ "project": "ada/game", "renew": true })).await["token"].as_str().unwrap().to_string();
    assert_ne!(renewed, token);
    assert_eq!(anyone(&app, &format!("/api/app/share?p={token}")).await.0, StatusCode::NOT_FOUND);
    let link = format!("/api/app/share?p={renewed}");

    let csrf = ada.csrf.clone();
    ada.browser.post("/settings/projects", &[("csrf", &csrf), ("project", "ada/game"), ("hidden", "1")]).await;
    assert_eq!(anyone(&app, &link).await.0, StatusCode::NOT_FOUND, "hidden");
    ada.browser.post("/settings/projects", &[("csrf", &csrf), ("project", "ada/game"), ("hidden", "0")]).await;
    assert_eq!(anyone(&app, &link).await.0, StatusCode::OK);

    let export = ada.get("/settings/export").await.json();
    assert_eq!(export["project_shares"][0]["project"], "ada/game");
    assert!(!export.to_string().contains(&renewed));

    ada.write("/api/app/shares/delete", json!({ "project": "ada/game" })).await;
    assert_eq!(anyone(&app, &link).await.0, StatusCode::NOT_FOUND);
    ada.write("/api/app/shares", json!({ "project": "ada/game" })).await;
    parallax_server::accounts::delete(&app.st.pool, ada.id).await.unwrap();
    assert_eq!(app.count("SELECT count(*) FROM project_shares WHERE user_id = $1", ada.id).await, 0);
    app.finish().await;
}

#[tokio::test]
async fn links_are_https_only_and_at_most_five() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    seed(&app, &ada).await;
    for url in ["http://example.com", "javascript:alert(1)", "https://127.0.0.1"] {
        let res = ada.send("/api/app/sharing", json!({ "links": [{ "url": url }] })).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{url}");
    }
    let six: Vec<Value> = (0..6).map(|i| json!({ "url": format!("https://example.com/{i}") })).collect();
    assert_eq!(ada.send("/api/app/sharing", json!({ "links": six })).await.status, StatusCode::BAD_REQUEST);
    let saved = ada.write("/api/app/sharing", json!({ "links": [{ "label": " My\u{202e} site ", "url": "https://Example.com/me" }] })).await;
    let want = json!([{ "label": "My site", "url": "https://example.com/me", "host": "example.com" }]);
    assert_eq!(saved["links"], want);
    assert_eq!(anyone(&app, "/api/app/profile?username=ada").await.1["links"], want);
    // Another switch alone leaves them.
    assert_eq!(ada.write("/api/app/sharing", json!({ "streak": false })).await["links"], want);
    assert_eq!(ada.get("/settings/export").await.json()["profile"]["profile_links"][0]["url"], "https://example.com/me");
    app.finish().await;
}

#[tokio::test]
async fn every_public_figure_obeys_the_switches() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut eve = person(&app, "Eve").await;
    seed(&app, &ada).await;

    const PROFILE: &str = "/api/app/profile?username=ada";
    const PROJECT: &str = "/api/app/profile/project?username=ada&name=ada%2Fgame";
    const STATS: &str = "/api/v1/users/ada/stats?features=languages,projects";
    const SUMMARY: &str = "/api/summary?user=ada";
    const BADGE: &str = "/api/v1/badge/ada/project/ada%2Fgame";

    // As before there was a choice.
    assert_eq!(
        ada.read("/api/app/sharing").await,
        json!({ "projects": true, "languages": true, "activity": true, "streak": true, "ai_tools": false, "project_details": false, "links": [] })
    );
    let profile = anyone(&app, PROFILE).await.1;
    assert_eq!(profile["days"].as_array().unwrap().len(), 30);
    assert!(profile.get("ai_tools").is_none() && profile["streak_days"].is_u64(), "{profile}");
    // Hidden time is in the language totals, on the profile and on the board alike.
    assert_eq!(profile["languages"], json!([{ "name": "Rust", "seconds": 900 }]));
    let board = eve.read("/api/app/leaderboard?period=week&language=Rust").await;
    assert_eq!((board[0]["username"].as_str(), board[0]["counted_s"].as_f64()), (Some("ada"), Some(900.0)), "{board}");
    assert!(board[0]["streak_days"].is_u64());
    assert_eq!(anyone(&app, BADGE).await.0, StatusCode::OK);

    ada.write("/api/app/sharing", json!({ "projects": false, "languages": false, "activity": false, "streak": false, "ai_tools": true })).await;

    let profile = anyone(&app, PROFILE).await.1;
    assert_eq!((&profile["projects"], &profile["languages"], &profile["days"], &profile["streak_days"]), (&json!([]), &json!([]), &json!([]), &Value::Null));
    assert_eq!(profile["ai_tools"], json!([{ "id": "claude-code", "name": "Claude Code", "prompts": 4 }]));
    assert_eq!(profile["shows"]["projects"], false);
    assert!(profile["all_time_counted_s"] == 900 && !profile.to_string().contains("ada/"), "{profile}");
    assert_eq!(anyone(&app, PROJECT).await.0, StatusCode::NOT_FOUND);

    let stats = anyone(&app, STATS).await.1;
    assert_eq!((stats["data"]["total_seconds"].as_i64(), &stats["data"]["streak"], &stats["data"]["languages"]), (Some(900), &json!(0), &json!([])), "{stats}");
    assert!(!stats.to_string().contains("ada/"), "{stats}");
    assert_eq!(anyone(&app, "/api/v1/users/ada/projects").await.1["projects"], json!([]));
    assert_eq!(anyone(&app, "/api/v1/users/ada/projects/details").await.1["projects"], json!([]));
    assert_eq!(anyone(&app, "/api/v1/users/ada/project/ada%2Fgame").await.0, StatusCode::NOT_FOUND);
    let summary = anyone(&app, SUMMARY).await.1;
    assert_eq!((&summary["languages"], &summary["projects"]), (&json!([]), &json!([{ "key": "Private projects", "total": 900 }])), "{summary}");
    assert_eq!(anyone(&app, BADGE).await.0, StatusCode::NOT_FOUND);

    // Off the language boards at once, still on the time board, without a streak.
    assert_eq!(eve.read("/api/app/leaderboard?period=week&language=Rust").await, json!([]));
    assert_eq!(eve.read("/api/app/leaderboard/languages?period=week").await, json!([]));
    let week = eve.read("/api/app/leaderboard?period=week").await;
    assert_eq!((week[0]["username"].as_str(), &week[0]["streak_days"]), (Some("ada"), &Value::Null), "{week}");

    // The person still sees their own.
    let own = ada.read(PROFILE).await;
    assert_eq!((own["days"].as_array().unwrap().len(), own["languages"][0]["seconds"].as_i64()), (30, Some(900)));
    assert!(own["streak_days"].is_u64() && own.to_string().contains("ada/game"));
    app.finish().await;
}

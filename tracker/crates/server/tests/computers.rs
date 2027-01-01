mod common;

use axum::http::{Method, StatusCode};
use common::review::{person, Person};
use common::{upload, Chain, TestApp};
use parallax_server::util::now;
use serde_json::{json, Value};

async fn computer(app: &TestApp, owner: &Person<'_>, name: &str) -> i64 {
    let id = owner.id;
    let c = app.st.pool.get().await.unwrap();
    c.query_one("INSERT INTO devices (user_id, token_hash, name, os) VALUES ($1, $2, $2, 'linux') RETURNING id", &[&id, &name])
        .await
        .unwrap()
        .get(0)
}

#[tokio::test]
async fn overlapping_time_on_two_computers_is_counted_once_in_the_total() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut eve = person(&app, "Eve").await;
    let id = ada.id;
    let laptop: i64 = app.count("SELECT id FROM devices WHERE user_id = $1", id).await;
    let desk = computer(&app, &ada, "desk").await;
    let start = "2025-03-02T10:00:00Z".parse::<chrono::DateTime<chrono::Utc>>().unwrap().timestamp();
    // 20 minutes on the laptop; the desk from the tenth minute for 20, then alone the next day.
    for (device, a, b) in [(laptop, 0, 1200), (desk, 600, 1800), (desk, 86_400, 86_700)] {
        app.exec(&format!(
            "INSERT INTO spans (device_id, user_id, start_ts, end_ts, class, rule) VALUES ({device}, {id}, {}, {}, 'editing', 'parallax_1')",
            start + a,
            start + b
        ))
        .await;
    }
    let r = ada.read("/api/app/computers/time?from=2025-03-02&to=2025-03-03").await;
    assert_eq!((r["total_s"].as_f64(), r["overlap_s"].as_f64()), (Some(2100.0), Some(600.0)));
    let computers: Vec<_> = r["computers"].as_array().unwrap().iter().map(|c| (c["name"].as_str().unwrap(), c["counted_s"].as_f64().unwrap())).collect();
    assert_eq!(computers, [("desk", 1500.0), ("laptop", 1200.0)]);
    assert_eq!(
        r["days"],
        json!([
            { "date": "2025-03-02", "total_s": 1800.0, "computers_s": [1200.0, 1200.0] },
            { "date": "2025-03-03", "total_s": 300.0, "computers_s": [300.0, 0.0] },
        ])
    );
    assert_eq!(eve.read("/api/app/computers/time?from=2025-03-02&to=2025-03-03").await["computers"], json!([]));
    assert_eq!(app.api(Method::GET, "/api/app/computers/time", None, Some(&ada.token)).await.status, StatusCode::UNAUTHORIZED);
    app.finish().await;
}

fn kinds(status: &Value) -> Vec<&str> {
    status["findings"].as_array().unwrap().iter().map(|f| f["kind"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn a_clock_ahead_is_noted_at_upload_and_forgotten_when_right() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let token = ada.token.clone();
    let mut refused = Chain::default();
    refused.editing("ada/game", now() + 3600.0, now() + 3700.0);
    assert_eq!(upload(&app, &token, refused.take()).await.status, StatusCode::BAD_REQUEST);
    let r = ada.read("/api/app/computers/status").await;
    assert_eq!(kinds(&r), ["clock"]);
    let export = ada.browser.get("/settings/export").await;
    assert!(export.json()["devices"][0]["clock_ahead_s"].as_f64().is_some_and(|s| s > 3000.0), "{}", export.body);
    let what = r["findings"][0]["what"].as_str().unwrap();
    assert!(what.starts_with("laptop's clock is about 6") && what.ends_with("refused until it is right."), "{what}");

    let mut right = Chain::default();
    right.editing("ada/game", now() - 600.0, now() - 300.0);
    assert_eq!(upload(&app, &token, right.take()).await.status, StatusCode::OK);
    let r = ada.read("/api/app/computers/status").await;
    assert_eq!(r["findings"], json!([]));
    assert!(r["computers"][0]["last_heard"].is_f64(), "{r}");
    assert_eq!(app.count("SELECT count(*) FROM devices WHERE user_id = $1 AND clock_ahead_s IS NOT NULL", ada.id).await, 0);
    app.finish().await;
}

#[tokio::test]
async fn status_says_what_is_not_being_counted() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut eve = person(&app, "Eve").await;
    let id = ada.id;
    let laptop: i64 = app.count("SELECT id FROM devices WHERE user_id = $1", id).await;
    let idle = computer(&app, &ada, "spare").await;
    let t = now();
    app.exec(&format!(
        "UPDATE devices SET last_seen_at = now() - interval '3 days', event_count = 2, last_event_ts = {t} - 260000 WHERE id = {laptop};
         UPDATE devices SET created_at = now() - interval '2 hours' WHERE id = {idle};
         INSERT INTO events (device_id, seq, ts, kind, body) VALUES
             ({laptop}, 1, {t} - 300000, 'prompt', '{{\"harness\": \"claude-code\"}}'),
             ({laptop}, 2, {t} - 290000, 'heartbeat', '{{\"editor\": \"vscode\"}}');
         INSERT INTO heartbeats (user_id, time, entity_hash, editor) VALUES ({id}, {t} - 60, 'h', 'zed');
         INSERT INTO projects (user_id, id, first_seen, last_seen) VALUES ({id}, 'C:', {t}, {t}), ({id}, 'ada/game', {t}, {t})"
    ))
    .await;
    let r = ada.read("/api/app/computers/status").await;
    assert_eq!(kinds(&r), ["nothing_sent", "uploads_stuck", "wide_folder"], "{r}");
    assert_eq!(r["findings"][2]["project"], "C:");
    assert_eq!((&r["computers"][0]["agents"][0]["name"], &r["computers"][0]["editors"][0]["name"]), (&json!("Claude Code"), &json!("vscode")));
    assert_eq!(r["editor_plugins"][0]["name"], "zed");
    // Uploading again, but two hours behind: it is catching up, not stuck.
    app.exec(&format!("UPDATE devices SET last_seen_at = now(), last_event_ts = {t} - 7200 WHERE id = {laptop}")).await;
    let r = ada.read("/api/app/computers/status").await;
    assert_eq!(kinds(&r), ["catching_up", "nothing_sent", "wide_folder"], "{r}");
    let other = eve.read("/api/app/computers/status").await;
    assert_eq!((kinds(&other).len(), other["computers"].as_array().unwrap().len()), (0, 1));
    assert_eq!(app.api(Method::GET, "/api/app/computers/status", None, Some(&ada.token)).await.status, StatusCode::UNAUTHORIZED);
    app.finish().await;
}

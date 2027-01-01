mod common;

use axum::http::{Method, StatusCode};
use common::review::person;
use common::TestApp;
use serde_json::{json, Value};

async fn counted(app: &TestApp, user: i64, day: &str, project: &str, seconds: f64) {
    app.exec(&format!("INSERT INTO user_days (user_id, day, project, class, seconds) VALUES ({user}, '{day}', '{project}', 'editing', {seconds})")).await;
}

#[tokio::test]
async fn levels_and_milestones_come_with_the_day_they_were_reached() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut eve = person(&app, "Eve").await;
    let id = ada.id;
    let empty = ada.read("/api/app/levels").await;
    assert_eq!((&empty["overall"]["level"], &empty["overall"]["reached_on"], &empty["languages"]), (&json!(0), &Value::Null, &json!([])));

    // Nine days in a row of one hour, on five projects in turn.
    for d in 1..=9 {
        counted(&app, id, &format!("2025-03-{d:02}"), &format!("p{}", (d - 1) % 5), 3600.0).await;
    }
    let device: i64 = app.count("SELECT id FROM devices WHERE user_id = $1", id).await;
    let start = "2025-03-02T10:00:00Z".parse::<chrono::DateTime<chrono::Utc>>().unwrap().timestamp();
    app.exec(&format!("INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule) VALUES ({device}, {id}, {start}, {start} + 5400, 'p1', 'editing', 'parallax_1')")).await;
    app.exec(&format!("INSERT INTO heartbeats (user_id, time, entity_hash, language) SELECT {id}, s, 'h' || s, 'Rust' FROM generate_series({start}, {start} + 5340, 60) s")).await;
    app.exec(&format!("INSERT INTO commits (user_id, project, sha, ts, files, added, removed) VALUES ({id}, 'p1', 'abcdef1', {start}, 1, 1, 1)")).await;

    let r = ada.read("/api/app/levels").await;
    let o = &r["overall"];
    assert_eq!((o["level"].as_u64(), o["counted_s"].as_f64(), o["next_level_s"].as_f64()), (Some(3), Some(32400.0), Some(57600.0)));
    assert_eq!((&o["reached_on"], &o["levels"][1]), (&json!("2025-03-09"), &json!({ "level": 2, "reached_on": "2025-03-04" })));
    assert_eq!((&r["languages"][0]["language"], r["languages"][0]["level"].as_u64(), &r["languages"][0]["reached_on"]), (&json!("Rust"), Some(1), &json!("2025-03-02")));
    let m = |name: &str| r["milestones"].as_array().unwrap().iter().find(|m| m["id"] == name).unwrap().clone();
    assert_eq!(m("hours-1")["reached_on"], "2025-03-01");
    assert_eq!((&m("hours-10")["reached_on"], m("hours-10")["value"].as_f64()), (&Value::Null, Some(9.0)));
    assert_eq!((&m("streak-7")["reached_on"], &m("streak-14")["reached_on"], m("streak-14")["value"].as_f64()), (&json!("2025-03-07"), &Value::Null, Some(9.0)));
    assert_eq!((&m("commit-1")["reached_on"], &m("projects-5")["reached_on"]), (&json!("2025-03-02"), &json!("2025-03-05")));
    assert_eq!((m("languages-5")["value"].as_f64(), r["longest_streak_days"].as_u64(), r["streak_days"].as_u64()), (Some(1.0), Some(9), Some(0)));

    assert_eq!(eve.read("/api/app/levels").await["overall"]["counted_s"], json!(0.0));
    assert_eq!(app.api(Method::GET, "/api/app/levels", None, None).await.status, StatusCode::UNAUTHORIZED);
    app.finish().await;
}

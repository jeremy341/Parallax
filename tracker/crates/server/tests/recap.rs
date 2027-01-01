mod common;

use std::time::Instant;

use axum::http::{Method, StatusCode};
use common::review::person;
use common::TestApp;
use serde_json::{json, Value};

async fn counted(app: &TestApp, user: i64, day: &str, project: &str, class: &str, seconds: f64) {
    app.exec(&format!("INSERT INTO user_days (user_id, day, project, class, seconds) VALUES ({user}, '{day}', '{project}', '{class}', {seconds})")).await;
}

fn utc(day: &str, hour: u32) -> i64 {
    format!("{day}T{hour:02}:00:00Z").parse::<chrono::DateTime<chrono::Utc>>().unwrap().timestamp()
}

#[tokio::test]
async fn a_month_is_summed_up_and_set_beside_the_one_before() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut eve = person(&app, "Eve").await;
    let id = ada.id;
    counted(&app, id, "2025-05-10", "ada/game", "editing", 600.0).await;
    for day in ["2025-06-02", "2025-06-03", "2025-06-04"] {
        counted(&app, id, day, "ada/game", "editing", 1800.0).await;
    }
    counted(&app, id, "2025-06-09", "ada/tool", "testing", 3600.0).await;
    counted(&app, id, "2025-06-09", "", "terminal", 100.0).await;
    counted(&app, id, "2025-06-09", "ada/tool", "agent", 9999.0).await;
    let device: i64 = app.count("SELECT id FROM devices WHERE user_id = $1", id).await;
    let (a, b) = (utc("2025-06-02", 14), utc("2025-06-09", 9));
    app.exec(&format!(
        "INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule) VALUES
            ({device}, {id}, {a}, {a} + 1800, 'ada/game', 'editing', 'parallax_1'),
            ({device}, {id}, {b}, {b} + 3600, 'ada/tool', 'testing', 'parallax_1')"
    ))
    .await;
    app.exec(&format!("INSERT INTO heartbeats (user_id, time, entity_hash, language) SELECT {id}, s, 'h' || s, 'Rust' FROM generate_series({b}, {b} + 540, 60) s")).await;
    app.exec(&format!("INSERT INTO user_tool_days (user_id, day, project, harness, prompts) VALUES ({id}, '2025-06-09', 'ada/tool', 'claude-code', 7)")).await;
    app.exec(&format!("INSERT INTO commits (user_id, project, sha, ts, files, added, removed) VALUES ({id}, 'ada/tool', 'abcdef1', {b}, 1, 2, 3), ({id}, 'ada/tool', 'abcdef2', {a} - 5000000, 1, 2, 3)")).await;

    let r = ada.read("/api/app/recap?month=2025-06").await;
    assert_eq!((&r["kind"], &r["from"], &r["to"], &r["running"]), (&json!("month"), &json!("2025-06-01"), &json!("2025-06-30"), &json!(false)));
    assert_eq!((r["counted_s"].as_f64(), r["active_days"].as_u64(), r["longest_streak_days"].as_u64()), (Some(9100.0), Some(4), Some(3)));
    assert_eq!(r["best_day"]["date"], "2025-06-09");
    assert_eq!((&r["projects"][0]["project"], r["project_count"].as_u64()), (&json!("ada/game"), Some(2)));
    assert_eq!(r["kinds"][0], json!({ "kind": "editing", "seconds": 5400.0 }));
    assert_eq!(r["languages"], json!([{ "name": "Rust", "seconds": 660.0 }]));
    assert_eq!((&r["ai_tools"][0]["name"], r["prompts"].as_u64(), r["commits"].as_u64()), (&json!("Claude Code"), Some(7), Some(1)));
    assert_eq!((r["busiest_weekday"]["weekday"].as_u64(), r["busiest_hour"]["hour"].as_u64()), (Some(1), Some(9)));
    assert_eq!(r["days"].as_array().unwrap().len(), 30);
    assert_eq!((r["previous"]["counted_s"].as_f64(), r["previous"]["change_s"].as_f64()), (Some(600.0), Some(8500.0)));

    let year = ada.read("/api/app/recap?year=2025").await;
    assert_eq!((year["counted_s"].as_f64(), year["month_seconds"][5].as_f64(), &year["previous"]), (Some(9700.0), Some(9100.0), &Value::Null));
    assert_eq!(ada.read("/api/app/recap").await["running"], true);
    assert_eq!(eve.read("/api/app/recap?month=2025-06").await["counted_s"], json!(0.0));
    assert_eq!(app.api(Method::GET, "/api/app/recap", None, Some(&ada.token)).await.status, StatusCode::UNAUTHORIZED);
    for bad in ["month=2999-01", "month=june", "year=1900", "month=2025-06&year=2025"] {
        assert_eq!(ada.get(&format!("/api/app/recap?{bad}")).await.status, StatusCode::BAD_REQUEST, "{bad}");
    }
    app.finish().await;
}

/// A year of eight-hour days: 60,000 spans, 350,000 editor reports, commits and prompts.
#[tokio::test]
async fn a_heavy_year_is_read_quickly() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let id = ada.id;
    let device: i64 = app.count("SELECT id FROM devices WHERE user_id = $1", id).await;
    let start = utc("2025-01-01", 9);
    app.exec(&format!(
        "INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule)
         SELECT {device}, {id}, {start} + d * 86400 + n * 180, {start} + d * 86400 + n * 180 + 150, 'p' || (n % 20), 'editing', 'parallax_1'
         FROM generate_series(0, 364) d, generate_series(0, 159) n;
         INSERT INTO heartbeats (user_id, time, entity_hash, language)
         SELECT {id}, {start} + d * 86400 + n * 30, 'h', CASE WHEN (n / 40) % 2 = 0 THEN 'Rust' ELSE 'Go' END
         FROM generate_series(0, 364) d, generate_series(0, 959) n;
         INSERT INTO user_days (user_id, day, project, class, seconds)
         SELECT {id}, DATE '2025-01-01' + d, 'p' || p, 'editing', 1200 FROM generate_series(0, 364) d, generate_series(0, 19) p;
         INSERT INTO commits (user_id, project, sha, ts, files, added, removed)
         SELECT {id}, 'p1', to_hex(100000000 + n), {start} + n * 3000, 1, 1, 1 FROM generate_series(0, 9999) n;
         ANALYZE spans; ANALYZE heartbeats; ANALYZE user_days; ANALYZE commits;"
    ))
    .await;
    let began = Instant::now();
    let r = ada.read("/api/app/recap?year=2025").await;
    let took = began.elapsed();
    println!("heavy year recap: {took:?}");
    assert_eq!(r["active_days"], 365);
    assert!(r["languages"][0]["seconds"].as_f64().unwrap() > 1_000_000.0);
    assert!(took.as_secs_f64() < 10.0, "{took:?}");
    let began = Instant::now();
    assert!(ada.read("/api/app/levels").await["overall"]["level"].as_u64().unwrap() > 10);
    println!("heavy year levels: {:?}", began.elapsed());
    let began = Instant::now();
    assert_eq!(ada.read("/api/app/focus?from=2025-01-01&to=2025-12-31").await["longest"].as_array().unwrap().len(), 10);
    println!("heavy year focus: {:?}", began.elapsed());
    app.finish().await;
}

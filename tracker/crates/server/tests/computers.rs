mod common;

use axum::http::{Method, StatusCode};
use common::review::{person, Person};
use common::TestApp;
use serde_json::json;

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

mod common;

use axum::http::{Method, StatusCode};
use common::review::person;
use common::TestApp;
use serde_json::{json, Value};

#[tokio::test]
async fn short_gaps_do_not_break_a_stretch_and_are_not_counted() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut eve = person(&app, "Eve").await;
    let id = ada.id;
    let device: i64 = app.count("SELECT id FROM devices WHERE user_id = $1", id).await;
    let start = "2025-03-02T10:00:00Z".parse::<chrono::DateTime<chrono::Utc>>().unwrap().timestamp();
    // 20 min, 119 s off, 10 min elsewhere; 120 s off, 26 min; much later, 5 min.
    let spans = [(0, 1200, "ada/game"), (1319, 1919, "ada/tool"), (2039, 3599, "ada/tool"), (10_000, 10_300, "ada/game")];
    for (a, b, project) in spans {
        app.exec(&format!(
            "INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule)
             VALUES ({device}, {id}, {}, {}, '{project}', 'editing', 'parallax_1')",
            start + a,
            start + b
        ))
        .await;
    }
    let r = ada.read("/api/app/focus?from=2025-03-01&to=2025-03-31").await;
    assert_eq!(
        r["longest"],
        json!([
            { "date": "2025-03-02", "seconds": 1800.0, "project": "ada/game" },
            { "date": "2025-03-02", "seconds": 1560.0, "project": "ada/tool" },
            { "date": "2025-03-02", "seconds": 300.0, "project": "ada/game" },
        ])
    );
    assert_eq!((r["over_25_min"].as_u64(), r["average_over_25_min_s"].as_f64()), (Some(2), Some(1680.0)));
    let other = eve.read("/api/app/focus?from=2025-03-01&to=2025-03-31").await;
    assert_eq!((&other["longest"], &other["average_over_25_min_s"]), (&json!([]), &Value::Null));
    assert_eq!(app.api(Method::GET, "/api/app/focus", None, Some(&ada.token)).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(ada.get("/api/app/focus?from=2020-01-01&to=2025-01-01").await.status, StatusCode::BAD_REQUEST);
    app.finish().await;
}

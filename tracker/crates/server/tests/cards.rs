mod common;

use axum::http::{header, Method, StatusCode};
use common::review::person;
use common::TestApp;
use serde_json::json;

#[tokio::test]
async fn cards_are_for_public_profiles_and_obey_their_switches() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let id = ada.id;
    let device: i64 = app.count("SELECT id FROM devices WHERE user_id = $1", id).await;
    let start = parallax_server::util::now() as i64 - 2 * 86_400;
    let day = chrono::DateTime::from_timestamp(start, 0).unwrap().date_naive();
    app.exec(&format!(
        "UPDATE users SET timezone = 'UTC' WHERE id = {id};
         INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule)
         VALUES ({device}, {id}, {start}, {start} + 1200, 'ada/game', 'editing', 'parallax_1');
         INSERT INTO user_days (user_id, day, project, class, seconds) VALUES ({id}, '{day}', 'ada/game', 'editing', 1200);
         INSERT INTO heartbeats (user_id, time, entity_hash, project, language)
         SELECT {id}, s, 'h' || s, 'ada/game', '</text><script>' FROM generate_series({start}, {start} + 1140, 60) s"
    ))
    .await;

    app.exec(&format!("UPDATE users SET is_public = FALSE WHERE id = {id}")).await;
    let card = |name: &str| format!("/card/ada/{name}.svg");
    for name in ["totals", "languages", "year"] {
        assert_eq!(app.api(Method::GET, &card(name), None, None).await.status, StatusCode::NOT_FOUND, "private: {name}");
    }
    app.exec(&format!("UPDATE users SET is_public = TRUE WHERE id = {id}")).await;
    for name in ["totals", "languages", "year"] {
        let res = app.api(Method::GET, &card(name), None, None).await;
        assert_eq!(res.status, StatusCode::OK, "{name}: {}", res.body);
        assert_eq!(res.headers[header::CONTENT_TYPE], "image/svg+xml; charset=utf-8");
        assert_eq!(res.headers[header::CACHE_CONTROL], "public, max-age=300");
        assert!(res.headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap().starts_with("default-src 'none'"));
        assert!(res.body.contains("role=\"img\"") && res.body.contains("<title>ada&#39;s "), "{}", res.body);
        assert!(res.body.contains("prefers-color-scheme:dark") && res.body.contains("20m"), "{}", res.body);
        assert!(!res.body.contains("<script") && !res.body.contains("ada/game") && !res.body.contains("href") && !res.body.contains("url("));
        let light = app.api(Method::GET, &format!("{}?theme=light", card(name)), None, None).await;
        assert!(!light.body.contains("prefers-color-scheme"));
    }
    assert!(app.api(Method::GET, &card("languages"), None, None).await.body.contains("&lt;/text&gt;&lt;script&gt;"));
    assert!(app.api(Method::GET, &card("totals"), None, None).await.body.contains("Streak"));

    ada.write("/api/app/sharing", json!({ "languages": false, "activity": false, "streak": false })).await;
    assert_eq!(app.api(Method::GET, &card("languages"), None, None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(app.api(Method::GET, &card("year"), None, None).await.status, StatusCode::NOT_FOUND);
    assert!(!app.api(Method::GET, &card("totals"), None, None).await.body.contains("Streak"));
    assert_eq!(app.api(Method::GET, "/card/nobody/totals.svg", None, None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(app.api(Method::GET, "/card/ada/other.svg", None, None).await.status, StatusCode::NOT_FOUND);
    app.finish().await;
}

//! The person's own view of what the window in front was for, and that it changes no total. All data here is made up.

mod common;

use axum::http::StatusCode;
use common::{day_seconds, upload, user_id, Chain, TestApp};
use parallax_core::event::{Category, Kind};
use parallax_server::util::now;
use serde_json::{json, Value};

/// Ten minutes of editing from `start`, with `seen` written into the same log.
fn session(start: f64, seen: &[(f64, Category)]) -> Vec<Value> {
    let mut log = Chain::default();
    let mut left = seen.iter().peekable();
    let mut editing = Chain::default();
    editing.editing("game", start, start + 600.0);
    for e in editing.take() {
        let e: parallax_core::event::Event = serde_json::from_value(e).unwrap();
        while let Some(&(at, category)) = left.next_if(|s| s.0 < e.ts - start) {
            log.push(start + at, None, Kind::WindowKind { category: Some(category) });
        }
        log.push(e.ts, e.project.as_deref(), e.kind);
    }
    log.take()
}

#[tokio::test]
async fn a_person_sees_their_own_and_their_totals_stay_as_they_were() {
    let app = TestApp::new().await;
    let start = (now() / 86_400.0).floor() * 86_400.0 - 86_400.0 + 36_000.0;
    let day = |ts: f64| chrono::DateTime::from_timestamp(ts as i64, 0).unwrap().format("%Y-%m-%d").to_string();
    let today = format!("/api/app/windows?from={}&to={}", day(start), day(start));

    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let ada_token = ada.pair("laptop").await;
    let mut bob = app.browser();
    bob.sign_in("Bob", "bob@example.test").await;
    let bob_token = bob.pair("desktop").await;
    // The same ten minutes, Ada with a video in front for two of them, design for three, and a meeting page before any
    // of it was counted.
    let seen = [(0.0, Category::Video), (120.0, Category::Design), (300.0, Category::Unknown)];
    for (token, events) in [(&ada_token, session(start, &seen)), (&bob_token, session(start, &[]))] {
        let res = upload(&app, token, events).await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    }
    let (ada_id, bob_id) = (user_id(&app, "ada").await, user_id(&app, "bob").await);
    let counted = day_seconds(&app, ada_id).await;
    assert!(!counted.is_empty());
    assert_eq!(counted, day_seconds(&app, bob_id).await, "window kinds change no total");

    let read = |body: String| serde_json::from_str::<Value>(&body).unwrap();
    let res = ada.get(&today).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let got = read(res.body);
    assert_eq!((got["ever"].as_bool(), got["counted_s"].as_u64(), got["known_s"].as_u64()), (Some(true), Some(600), Some(300)), "{got}");
    assert_eq!(got["hint"], json!([{ "id": "video", "seconds": 120 }]));
    assert_eq!(got["labels"], json!([{ "id": "design", "seconds": 180 }]));
    let got = read(ada.get(&format!("{today}&project=other")).await.body);
    assert_eq!((got["counted_s"].as_u64(), got["known_s"].as_u64()), (Some(0), Some(0)));

    // A day she had the setting, but nothing is known of, differs from never having had it.
    let got = read(ada.get("/api/app/windows?from=2020-01-01&to=2020-01-01").await.body);
    assert_eq!((got["ever"].as_bool(), got["known_s"].as_u64()), (Some(true), Some(0)));
    // Bob reads only his own: ten counted minutes and nothing about windows.
    let got = read(bob.get(&today).await.body);
    assert_eq!((got["ever"].as_bool(), got["hint"].clone(), got["labels"].clone()), (Some(false), json!([]), json!([])), "{got}");
    assert_eq!(app.browser().get(&today).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(ada.get("/api/app/windows?from=2020-01-01&to=2026-01-01").await.status, StatusCode::BAD_REQUEST);

    let export = read(ada.get("/settings/export").await.body);
    let kept = export["events"].as_array().unwrap().iter().filter(|e| e["event"]["kind"] == "window_kind").count();
    assert_eq!(kept, 3);
}

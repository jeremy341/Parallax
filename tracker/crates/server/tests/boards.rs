mod common;

use axum::http::{Method, StatusCode};
use chrono::Utc;
use common::review::{person, Person};
use common::TestApp;
use serde_json::{json, Value};

async fn counted(app: &TestApp, user: i64, project: &str, class: &str, seconds: f64) {
    let today = Utc::now().date_naive();
    app.exec(&format!("INSERT INTO user_days (user_id, day, project, class, seconds) VALUES ({user}, '{today}', '{project}', '{class}', {seconds})")).await;
}

async fn make(p: &mut Person<'_>, name: &str) -> (i64, String) {
    let made = p.write("/api/app/boards", json!({ "name": name })).await;
    (made["id"].as_i64().unwrap(), made["code"].as_str().unwrap().to_string())
}

fn names(board: &Value) -> Vec<&str> {
    board["members"].as_array().unwrap().iter().map(|m| m["username"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn friends_see_totals_and_streak_and_nothing_else() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut bob = person(&app, "Bob").await;
    let mut eve = person(&app, "Eve").await;
    app.exec("UPDATE users SET is_public = FALSE").await;
    counted(&app, ada.id, "ada/secret", "editing", 1200.0).await;
    counted(&app, bob.id, "bob/hidden", "typing", 3600.0).await;
    counted(&app, bob.id, "bob/hidden", "agent", 90_000.0).await;

    let (id, code) = make(&mut ada, "  Club\u{7} ").await;
    assert!(code.len() >= 20);
    let preview = bob.read(&format!("/api/app/boards/invite?code={code}")).await;
    assert_eq!((&preview["name"], &preview["owner"]["username"], &preview["members"], &preview["joined"], &preview["id"]), (&json!("Club"), &json!("ada"), &json!(1), &json!(false), &Value::Null));
    assert_eq!(bob.get(&format!("/api/app/boards/board?id={id}")).await.status, StatusCode::NOT_FOUND);
    assert_eq!(bob.write("/api/app/boards/join", json!({ "code": code })).await["id"], id);
    bob.write("/api/app/boards/join", json!({ "code": code })).await;

    let board = bob.read(&format!("/api/app/boards/board?id={id}")).await;
    assert_eq!(names(&board), ["bob", "ada"]);
    assert_eq!((&board["owner"], &board["code"]), (&json!(false), &Value::Null));
    let first = &board["members"][0];
    assert_eq!((first["today_s"].as_f64(), first["week_s"].as_f64(), first["month_s"].as_f64(), &first["streak_days"]), (Some(3600.0), Some(3600.0), Some(3600.0), &json!(1)));
    let mut keys: Vec<&str> = first.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(keys, ["display_name", "me", "month_s", "owner", "streak_days", "today_s", "username", "week_s"]);
    assert!(!board.to_string().contains("secret") && !board.to_string().contains("hidden"));

    // Only its maker changes it.
    for (path, body) in [("rename", json!({ "id": id, "name": "x" })), ("renew", json!({ "id": id })), ("delete", json!({ "id": id })), ("remove", json!({ "id": id, "username": "ada" }))] {
        assert_eq!(bob.send(&format!("/api/app/boards/{path}"), body).await.status, StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(ada.send("/api/app/boards/leave", json!({ "id": id })).await.status, StatusCode::CONFLICT);
    assert_eq!(eve.send("/api/app/boards/leave", json!({ "id": id })).await.status, StatusCode::NOT_FOUND);
    assert_eq!(ada.send("/api/app/boards/rename", json!({ "id": id, "name": "y", "csrf": "no" })).await.status, StatusCode::FORBIDDEN);
    assert_eq!(app.api(Method::GET, &format!("/api/app/boards/invite?code={code}"), None, None).await.status, StatusCode::UNAUTHORIZED);

    ada.write("/api/app/boards/rename", json!({ "id": id, "name": "Friends" })).await;
    assert_eq!(bob.read("/api/app/boards").await["boards"][0]["name"], "Friends");
    assert_eq!(bob.get("/settings/export").await.json()["boards"][0]["name"], "Friends");

    let fresh = ada.write("/api/app/boards/renew", json!({ "id": id })).await["code"].as_str().unwrap().to_string();
    assert_eq!(eve.send("/api/app/boards/join", json!({ "code": code })).await.status, StatusCode::NOT_FOUND);
    eve.write("/api/app/boards/join", json!({ "code": fresh })).await;
    ada.write("/api/app/boards/remove", json!({ "id": id, "username": "bob" })).await;
    assert_eq!(bob.get(&format!("/api/app/boards/board?id={id}")).await.status, StatusCode::NOT_FOUND);
    eve.write("/api/app/boards/leave", json!({ "id": id })).await;
    ada.write("/api/app/boards/delete", json!({ "id": id })).await;
    assert_eq!(ada.read("/api/app/boards").await["boards"], json!([]));
    app.finish().await;
}

#[tokio::test]
async fn banned_people_and_full_boards_and_limits() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut bob = person(&app, "Bob").await;
    let (id, code) = make(&mut ada, "Club").await;
    bob.write("/api/app/boards/join", json!({ "code": code })).await;

    app.exec(&format!("UPDATE users SET trust = 'banned' WHERE id = {}", bob.id)).await;
    assert_eq!(names(&ada.read(&format!("/api/app/boards/board?id={id}")).await), ["ada"]);
    assert_eq!(bob.send("/api/app/boards/join", json!({ "code": code })).await.status, StatusCode::UNAUTHORIZED);

    app.exec("INSERT INTO users (hca_sub, username) SELECT 'f' || n, 'filler' || n FROM generate_series(1, 49) n").await;
    app.exec(&format!("INSERT INTO board_members (board_id, user_id) SELECT {id}, id FROM users WHERE username LIKE 'filler%' LIMIT 48")).await;
    let mut eve = person(&app, "Eve").await;
    assert_eq!(eve.read(&format!("/api/app/boards/invite?code={code}")).await["full"], true);
    assert_eq!(eve.send("/api/app/boards/join", json!({ "code": code })).await.status, StatusCode::CONFLICT);

    for n in 1..10 {
        make(&mut ada, &format!("b{n}")).await;
    }
    assert_eq!(ada.send("/api/app/boards", json!({ "name": "one more" })).await.status, StatusCode::CONFLICT);
    assert_eq!(ada.send("/api/app/boards", json!({ "name": "  " })).await.status, StatusCode::BAD_REQUEST);

    app.st.limits.stop_clock();
    let mut last = StatusCode::OK;
    for _ in 0..40 {
        last = eve.get("/api/app/boards/invite?code=nothing").await.status;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
    app.finish().await;
}

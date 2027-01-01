mod common;

use axum::http::{Method, StatusCode};
use common::review::person;
use common::TestApp;
use serde_json::{json, Value};

/// Two projects with counted time on two days, as an upload would store it.
async fn seed(app: &TestApp, user_id: i64) {
    for (project, day, seconds) in [("ada/game", "2025-03-02", 600), ("ada/tool", "2025-03-03", 300), ("ada/old", "2025-03-03", 100)] {
        app.exec(&format!(
            "INSERT INTO projects (user_id, id, first_seen, last_seen) VALUES ({user_id}, '{project}', 1740900000, 1741000000) ON CONFLICT DO NOTHING;
             INSERT INTO user_days (user_id, day, project, class, seconds) VALUES ({user_id}, '{day}', '{project}', 'editing', {seconds})"
        ))
        .await;
    }
}

#[tokio::test]
async fn labels_are_cleaned_totalled_by_tag_and_kept_through_a_merge() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut eve = person(&app, "Eve").await;
    seed(&app, ada.id).await;

    let saved = ada
        .write(
            "/api/app/projects/labels",
            json!({ "name": "ada/game", "tags": ["Game", "game ", " small\u{202e}\n jam "] }),
        )
        .await;
    assert_eq!(saved, json!({ "name": "ada/game", "tags": ["game", "small jam"] }));
    ada.write("/api/app/projects/labels", json!({ "name": "ada/old", "tags": ["small jam"] })).await;

    for (body, why) in [
        (json!({ "name": "ada/game", "tags": ["a", "b", "c", "d", "e", "f"] }), "too many tags"),
        (json!({ "name": "ada/game", "tags": ["x".repeat(25)] }), "long tag"),
    ] {
        assert_eq!(ada.send("/api/app/projects/labels", body).await.status, StatusCode::BAD_REQUEST, "{why}");
    }
    for gone in ["color", "description"] {
        let res = ada.send("/api/app/projects/labels", json!({ "name": "ada/game", gone: "teal" })).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{gone}");
    }
    assert_eq!(eve.send("/api/app/projects/labels", json!({ "name": "ada/game" })).await.status, StatusCode::NOT_FOUND);
    assert_eq!(ada.send("/api/app/projects/labels", json!({ "name": "ada/game", "csrf": "no" })).await.status, StatusCode::FORBIDDEN);

    let totals = ada.read("/api/app/projects/tags?from=2025-03-01&to=2025-03-31").await;
    assert_eq!((totals["total_s"].as_f64(), totals["untagged_s"].as_f64()), (Some(1000.0), Some(300.0)));
    assert_eq!(
        totals["tags"],
        json!([
            { "tag": "small jam", "counted_s": 700.0, "projects": ["ada/game", "ada/old"] },
            { "tag": "game", "counted_s": 600.0, "projects": ["ada/game"] },
        ])
    );
    assert_eq!(app.api(Method::GET, "/api/app/projects/tags", None, Some(&ada.token)).await.status, StatusCode::UNAUTHORIZED);

    // Merged into a project with no label of its own, the label comes along; the target's own one wins.
    let csrf = ada.csrf.clone();
    let res = ada.browser.post("/settings/projects/merge", &[("csrf", &csrf), ("from", "ada/game"), ("into", "ada/tool")]).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let tool = ada.read("/api/app/project?name=ada%2Ftool").await;
    assert_eq!(tool["tags"], json!(["game", "small jam"]));
    ada.write("/api/app/projects/labels", json!({ "name": "ada/tool" })).await;
    let tool = ada.read("/api/app/project?name=ada%2Ftool").await;
    assert_eq!(tool["tags"], json!([]));
    let res = ada.browser.post("/settings/projects/unmerge", &[("csrf", &csrf), ("alias", "ada/game")]).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(ada.read("/api/app/project?name=ada%2Fgame").await["tags"], json!(["game", "small jam"]));

    let export = ada.get("/settings/export").await.json();
    assert_eq!(export["project_labels"].as_array().unwrap().len(), 3);
    assert_eq!(export["profile"]["profile_project_details"], false);
    parallax_server::accounts::delete(&app.st.pool, ada.id).await.unwrap();
    assert_eq!(app.count("SELECT count(*) FROM project_labels WHERE user_id = $1", ada.id).await, 0);
    app.finish().await;
}

#[tokio::test]
async fn others_see_tags_only_when_turned_on() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut eve = person(&app, "Eve").await;
    let id = ada.id;
    let today = chrono::Utc::now().date_naive();
    app.exec(&format!("UPDATE users SET is_public = TRUE, timezone = 'UTC' WHERE id = {id}")).await;
    for (project, hidden) in [("ada/game", false), ("ada/secret", true)] {
        app.exec(&format!(
            "INSERT INTO projects (user_id, id, hidden, first_seen, last_seen) VALUES ({id}, '{project}', {hidden}, 1, 2);
             INSERT INTO user_days (user_id, day, project, class, seconds) VALUES ({id}, '{today}', '{project}', 'editing', 600)"
        ))
        .await;
        ada.write("/api/app/projects/labels", json!({ "name": project, "tags": ["tag"] })).await;
    }

    let seen = eve.read("/api/app/profile?username=ada").await;
    let rows = seen["projects"].as_array().unwrap();
    let row = |name: &str| rows.iter().find(|r| r["name"] == name).unwrap();
    assert_eq!(row("ada/game"), &json!({ "name": "ada/game", "seconds": 600 }));
    assert_eq!(row("Private projects"), &json!({ "name": "Private projects", "seconds": 600 }));
    let page = eve.read("/api/app/profile/project?username=ada&name=ada%2Fgame").await;
    assert_eq!(page.get("tags"), None);

    assert_eq!(ada.write("/api/app/sharing", json!({ "project_details": true })).await["project_details"], true);
    let page = eve.read("/api/app/profile/project?username=ada&name=ada%2Fgame").await;
    assert_eq!(page["tags"], json!(["tag"]));
    let seen: Value = eve.read("/api/app/profile?username=ada").await;
    assert!(!seen.to_string().contains("ada/secret"));
    assert_eq!(eve.get("/api/app/profile/project?username=ada&name=ada%2Fsecret").await.status, StatusCode::NOT_FOUND);
    app.finish().await;
}

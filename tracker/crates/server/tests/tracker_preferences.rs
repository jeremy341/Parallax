mod common;

use axum::http::Method;
use common::review::person;
use common::TestApp;
use serde_json::{json, Value};

#[tokio::test]
async fn a_computer_is_told_its_owners_hidden_projects_under_every_name() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    let eve = person(&app, "Eve").await;
    let id = ada.id;
    let named = |token: String| {
        let app = &app;
        async move { app.api(Method::GET, "/api/v1/device/tracking-preferences", None, Some(&token)).await.json() }
    };
    assert_eq!(named(ada.token.clone()).await, json!({ "markdown_reading": false, "hidden_projects": [] }));
    app.exec(&format!(
        "INSERT INTO projects (user_id, id, hidden, first_seen, last_seen) VALUES
             ({id}, 'ada/secret', TRUE, 1, 2), ({id}, 'ada/open', FALSE, 1, 2), ({id}, 'ada/old-secret', FALSE, 1, 2);
         INSERT INTO project_aliases (user_id, alias, canonical) VALUES ({id}, 'ada/old-secret', 'ada/secret')"
    ))
    .await;
    let seen: Value = named(ada.token.clone()).await;
    assert_eq!(seen["hidden_projects"], json!(["ada/old-secret", "ada/secret"]));
    assert_eq!(named(eve.token.clone()).await["hidden_projects"], json!([]));
    app.finish().await;
}

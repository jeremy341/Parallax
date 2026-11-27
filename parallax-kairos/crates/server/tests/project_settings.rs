mod common;

use axum::http::{header, StatusCode};
use common::{user_id, Browser, TestApp};
use serde_json::{json, Value};

const API: &str = "/api/app/project-settings";

fn project(n: char) -> String {
    format!("project:v1:{}", n.to_string().repeat(64))
}

async fn add_project(app: &TestApp, username: &str, id: &str) {
    app.st
        .pool
        .get()
        .await
        .unwrap()
        .execute(
            "INSERT INTO projects (user_id,id,first_seen,last_seen) VALUES ($1,$2,1,2)",
            &[&user_id(app, username).await, &id],
        )
        .await
        .unwrap();
}

async fn body(browser: &mut Browser<'_>, id: &str, hidden: bool) -> Value {
    json!({"csrf":browser.csrf().await,"project":id,"display_name":"My project","repo_url":"https://github.com/user/repo","hidden":hidden})
}

#[tokio::test]
async fn settings_are_owner_only_csrf_protected_and_never_infer_identity() {
    let app = TestApp::new().await;
    let p = project('a');
    let mut anon = app.browser();
    let response = anon.get(&format!("{API}?project={p}")).await;
    assert_eq!(response.status, StatusCode::UNAUTHORIZED);
    assert_eq!(response.headers[header::CACHE_CONTROL], "no-store");

    let mut owner = app.browser();
    owner.sign_in("Ada", "ada@example.com").await;
    add_project(&app, "ada", &p).await;
    let before = owner.get(&format!("{API}?project={p}")).await;
    assert_eq!(before.status, StatusCode::OK, "{}", before.body);
    assert_eq!(
        before.json(),
        json!({"project":p,"display_name":null,"repo_url":null,"hidden":true})
    );

    let mut other = app.browser();
    other.sign_in("Grace", "grace@example.com").await;
    assert_eq!(
        other.get(&format!("{API}?project={p}")).await.status,
        StatusCode::NOT_FOUND
    );
    let theft = body(&mut other, &p, false).await;
    assert_eq!(other.json(API, theft).await.status, StatusCode::NOT_FOUND);

    let mut update = body(&mut owner, &p, true).await;
    update["csrf"] = json!("wrong");
    assert_eq!(owner.json(API, update).await.status, StatusCode::FORBIDDEN);
    let update = body(&mut owner, &p, true).await;
    let saved = owner.json(API, update).await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    assert_eq!(saved.json()["display_name"], "My project");
    assert_eq!(saved.json()["repo_url"], "https://github.com/user/repo");
    assert_eq!(saved.json()["hidden"], true);
    let dashboard = owner.get("/api/app/dashboard").await;
    assert_eq!(dashboard.status, StatusCode::OK, "{}", dashboard.body);
    assert_eq!(dashboard.json()["project_labels"][&p], "My project");
    let detail = owner.get(&format!("/api/app/project?name={p}")).await;
    assert_eq!(detail.status, StatusCode::OK, "{}", detail.body);
    assert_eq!(detail.json()["name"], p);
    assert_eq!(detail.json()["display_name"], "My project");
    let export = owner.get("/settings/export").await;
    assert!(
        export.body.contains("My project"),
        "project label must be in owner export"
    );
    app.finish().await;
}

#[tokio::test]
async fn invalid_fields_do_not_mutate_settings_and_can_be_explicitly_cleared() {
    let app = TestApp::new().await;
    let mut owner = app.browser();
    owner.sign_in("Ada", "ada@example.com").await;
    let p = project('b');
    add_project(&app, "ada", &p).await;
    for (field, value) in [
        ("display_name", "a\nb".to_string()),
        ("display_name", "x".repeat(81)),
        ("repo_url", "https://github.com/u/r?token=private".into()),
        ("repo_url", "https://u:p@github.com/u/r".into()),
        ("repo_url", "https://localhost/internal".into()),
    ] {
        let mut update = body(&mut owner, &p, false).await;
        update[field] = json!(value);
        assert_eq!(
            owner.json(API, update).await.status,
            StatusCode::BAD_REQUEST
        );
    }
    let unchanged = owner.get(&format!("{API}?project={p}")).await.json();
    assert_eq!(unchanged["display_name"], Value::Null);
    assert_eq!(unchanged["hidden"], true);
    let mut update = body(&mut owner, &p, true).await;
    assert_eq!(owner.json(API, update.clone()).await.status, StatusCode::OK);
    update["display_name"] = Value::Null;
    update["repo_url"] = Value::Null;
    let cleared = owner.json(API, update).await.json();
    assert_eq!(cleared["display_name"], Value::Null);
    assert_eq!(cleared["repo_url"], Value::Null);
    app.finish().await;
}

#[tokio::test]
async fn alias_settings_apply_visibility_to_the_whole_owner_group() {
    let app = TestApp::new().await;
    let mut owner = app.browser();
    owner.sign_in("Ada", "ada@example.com").await;
    let p = project('c');
    let alias = project('d');
    add_project(&app, "ada", &p).await;
    add_project(&app, "ada", &alias).await;
    let uid = user_id(&app, "ada").await;
    app.st.pool.get().await.unwrap().execute(
        "INSERT INTO user_days(user_id,day,project,class,seconds) VALUES($1,CURRENT_DATE,$2,'editing',60)",
        &[&uid,&p],
    ).await.unwrap();
    app.st
        .pool
        .get()
        .await
        .unwrap()
        .execute(
            "INSERT INTO project_aliases(user_id,alias,canonical) VALUES($1,$2,$3)",
            &[&uid, &alias, &p],
        )
        .await
        .unwrap();
    let update = body(&mut owner, &alias, false).await;
    let saved = owner.json(API, update).await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    assert_eq!(saved.json()["project"], p);
    assert_eq!(saved.json()["hidden"], false);
    let c = app.st.pool.get().await.unwrap();
    let hidden: i64 = c
        .query_one(
            "SELECT count(*) FROM projects WHERE user_id=$1 AND hidden",
            &[&uid],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(hidden, 0);
    let canonical = owner.get(&format!("{API}?project={p}")).await.json();
    assert_eq!(canonical["display_name"], "My project");
    let mut anonymous = app.browser();
    let public = anonymous.get("/@ada").await;
    assert_eq!(public.status, StatusCode::OK, "{}", public.body);
    assert!(public.body.contains("My project"));
    let update = body(&mut owner, &p, true).await;
    assert_eq!(owner.json(API, update).await.status, StatusCode::OK);
    let hidden: i64 = c
        .query_one(
            "SELECT count(*) FROM projects WHERE user_id=$1 AND hidden",
            &[&uid],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(hidden, 2);
    let private = anonymous.get("/@ada").await;
    assert!(!private.body.contains("My project"));
    let audit: i64 = c
        .query_one(
            "SELECT count(*) FROM audit_log WHERE actor_id=$1 AND action='project.settings'",
            &[&uid],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(audit, 2);
    drop(c);
    app.finish().await;
}

#[tokio::test]
async fn evidence_captures_only_the_selected_owners_explicit_metadata_once() {
    let app = TestApp::new().await;
    let mut owner = app.browser();
    owner.sign_in("Ada", "ada@example.com").await;
    let mut reviewer = app.browser();
    reviewer.sign_in("Rev", "rev@example.com").await;
    app.exec("UPDATE users SET role='reviewer' WHERE username='rev'")
        .await;
    let selected = project('e');
    let unrelated = project('f');
    add_project(&app, "ada", &selected).await;
    add_project(&app, "ada", &unrelated).await;
    app.st.pool.get().await.unwrap().execute(
        "UPDATE projects SET repo_url='https://github.com/legacy/inferred' WHERE user_id=$1 AND id=$2",
        &[&user_id(&app,"ada").await,&selected]
    ).await.unwrap();
    let t = parallax_server::util::now();
    let csrf = owner.csrf().await;
    let preview_body = json!({
        "csrf":csrf,"project":selected,"start":t-300.0,"end":t-1.0,
        "reviewer_username":"rev","program_slug":null
    });
    let before_consent = owner
        .json("/api/app/evidence/preview", preview_body.clone())
        .await;
    assert_eq!(
        before_consent.status,
        StatusCode::OK,
        "{}",
        before_consent.body
    );
    assert_eq!(
        before_consent.json()["packet"]["snapshot"]["project_metadata"],
        json!({
            "display_name":null,"repo_url":null
        })
    );
    let update = body(&mut owner, &selected, true).await;
    assert_eq!(owner.json(API, update).await.status, StatusCode::OK);
    let mut private = body(&mut owner, &unrelated, true).await;
    private["display_name"] = json!("Unrelated private name");
    assert_eq!(owner.json(API, private).await.status, StatusCode::OK);
    let preview = owner.json("/api/app/evidence/preview", preview_body).await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    let packet = preview.json()["packet"].clone();
    assert_eq!(packet["snapshot"]["project"], selected);
    assert_eq!(
        packet["snapshot"]["project_metadata"],
        json!({
            "display_name":"My project","repo_url":"https://github.com/user/repo"
        })
    );
    assert!(!packet["snapshot"]
        .to_string()
        .contains("Unrelated private name"));

    let mut replacement = body(&mut owner, &selected, true).await;
    replacement["display_name"] = json!("Changed later");
    replacement["repo_url"] = Value::Null;
    assert_eq!(owner.json(API, replacement).await.status, StatusCode::OK);
    let path = format!("/api/app/evidence/{}", packet["id"].as_str().unwrap());
    let stored = owner.get(&path).await.json()["packet"].clone();
    assert_eq!(stored["snapshot"], packet["snapshot"]);
    assert_eq!(stored["snapshot_hash"], packet["snapshot_hash"]);
    let submitted = owner
        .json(
            &format!("{path}/submit"),
            json!({
                "csrf":csrf,"expected_hash":packet["snapshot_hash"]
            }),
        )
        .await;
    assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.body);
    let reviewed = reviewer.get(&path).await.json()["packet"].clone();
    assert_eq!(reviewed["snapshot"], packet["snapshot"]);
    app.finish().await;
}

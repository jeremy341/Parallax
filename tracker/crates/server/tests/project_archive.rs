mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use common::{upload, Browser, Chain, Resp, TestApp};
use parallax_server::util::now;
use serde_json::{json, Value};

async fn post(b: &Browser<'_>, name: &str, archived: bool, csrf: &str, origin: &str) -> Resp {
    send_json(b, "/api/app/projects/archive", json!({"name": name, "archived": archived, "csrf": csrf}), origin).await
}

async fn send_json(b: &Browser<'_>, endpoint: &str, body: Value, origin: &str) -> Resp {
    let cookie = b.jar.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
    b.app.send(Request::post(endpoint)
        .header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, cookie)
        .header(header::ORIGIN, origin).body(Body::from(body.to_string())).unwrap()).await
}

fn row<'a>(rows: &'a Value, id: &str) -> &'a Value {
    rows.as_array().unwrap().iter().find(|r| r["name"] == id).expect("project in catalog")
}

#[tokio::test]
async fn archive_is_private_reversible_and_keeps_activity_and_old_links() {
    let app = TestApp::new().await;
    let mut owner = app.browser();
    owner.sign_in("Ada", "ada@example.test").await;
    let mut other = app.browser();
    other.sign_in("Bea", "bea@example.test").await;
    let mut anon = app.browser();
    assert_eq!(anon.get("/api/app/projects").await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(post(&anon, "ada/repo", true, "fake", &app.url).await.status, StatusCode::UNAUTHORIZED);

    let key = owner.pair("ada-workstation").await;
    let t = now() - 3600.0;
    let mut c = Chain::default();
    c.editing("ada/repo", t, t + 1200.0);
    c.editing("just-local", t + 1300.0, t + 1700.0);
    assert_eq!(upload(&app, &key, c.take()).await.status, StatusCode::OK);
    app.exec("UPDATE projects SET hidden = true WHERE id = 'ada/repo';
        INSERT INTO projects (user_id, id, repo_url, first_seen, last_seen)
        SELECT id, 'unsafe-repo', 'https://private-token@example.test/repo', 1, 2 FROM users WHERE username = 'ada';
        INSERT INTO projects (user_id, id, first_seen, last_seen)
        SELECT id, 'cold-archive', 1, 2 FROM users WHERE username = 'ada';").await;

    let list = owner.get("/api/app/projects").await;
    assert_eq!(list.status, StatusCode::OK);
    assert_eq!(list.headers[header::CACHE_CONTROL], "no-store");
    let rows = list.json();
    let known = row(&rows, "ada/repo");
    assert_eq!(known["repo_url"], "https://github.com/ada/repo");
    assert_eq!(known["archived"], false);
    assert!(known["counted_s"].as_f64().unwrap() > 0.0);
    assert_eq!(row(&rows, "just-local")["repo_url"], Value::Null);
    assert_eq!(row(&rows, "unsafe-repo")["repo_url"], Value::Null);
    assert_eq!(row(&rows, "cold-archive")["counted_s"], 0.0);
    assert_eq!(other.get("/api/app/projects").await.json(), json!([]));

    let csrf = owner.get("/api/app/me").await.json()["csrf"].as_str().unwrap().to_owned();
    let other_csrf = other.get("/api/app/me").await.json()["csrf"].as_str().unwrap().to_owned();
    assert_eq!(post(&other, "ada/repo", true, &other_csrf, &app.url).await.status, StatusCode::NOT_FOUND);
    assert_eq!(post(&owner, "ada/repo", true, "wrong", &app.url).await.status, StatusCode::FORBIDDEN);
    assert_eq!(post(&owner, "ada/repo", true, &csrf, "https://elsewhere.example").await.status, StatusCode::FORBIDDEN);

    let detail = "/api/app/project?name=ada%2Frepo";
    let original = owner.get(detail).await.json();
    let result = post(&owner, "ada/repo", true, &csrf, &app.url).await;
    assert_eq!(result.status, StatusCode::OK);
    assert_eq!(result.headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(result.json(), json!({"name": "ada/repo", "archived": true}));
    let archived = owner.get(detail).await.json();
    assert_eq!(archived["archived"], true);
    assert_eq!(archived["hidden"], true);
    assert_eq!(archived["total_counted_s"], original["total_counted_s"]);
    assert_eq!(archived["days"], original["days"]);
    assert_eq!(owner.get("/api/app/projects").await.json().as_array().unwrap().iter().filter(|r| r["archived"] == true).count(), 1);
    assert_eq!(other.get(detail).await.status, StatusCode::NOT_FOUND);

    assert_eq!(post(&owner, "ada/repo", false, &csrf, &app.url).await.status, StatusCode::OK);
    assert_eq!(owner.get(detail).await.json(), original);
    assert_eq!(post(&owner, "cold-archive", true, &csrf, &app.url).await.status, StatusCode::OK);
    let list = owner.get("/api/app/projects").await.json();
    assert_eq!(row(&list, "cold-archive")["archived"], true);
    app.finish().await;
}

#[tokio::test]
async fn old_alias_archives_the_group_and_restore_clears_it() {
    let app = TestApp::new().await;
    let mut owner = app.browser();
    owner.sign_in("Ada", "ada@example.test").await;
    app.exec("INSERT INTO projects (user_id, id, first_seen, last_seen)
        SELECT id, p, 1, 2 FROM users CROSS JOIN unnest(ARRAY['old', 'new']) p WHERE username = 'ada';
        INSERT INTO project_aliases (user_id, alias, canonical) SELECT id, 'old', 'new' FROM users WHERE username = 'ada';").await;
    let csrf = owner.get("/api/app/me").await.json()["csrf"].as_str().unwrap().to_owned();
    assert_eq!(post(&owner, "old", true, &csrf, &app.url).await.json(), json!({"name": "new", "archived": true}));
    assert_eq!(owner.get("/api/app/projects").await.json().as_array().unwrap().len(), 1);
    assert_eq!(owner.get("/api/app/project?name=old").await.json()["archived"], true);
    assert_eq!(post(&owner, "new", false, &csrf, &app.url).await.json(), json!({"name": "new", "archived": false}));
    assert_eq!(owner.get("/api/app/project?name=old").await.json()["archived"], false);
    app.finish().await;
}

#[tokio::test]
async fn privately_set_a_repository_and_remove_it_without_exposing_it() {
    let app = TestApp::new().await;
    let mut owner = app.browser();
    owner.sign_in("Ada", "ada@example.test").await;
    let mut other = app.browser();
    other.sign_in("Bea", "bea@example.test").await;
    let mut anon = app.browser();
    app.exec("UPDATE users SET is_public=true WHERE username='ada';
        INSERT INTO projects(user_id, id, repo_url, first_seen, last_seen)
        SELECT id, 'ada/repo', 'https://github.com/ada/repo', 1, 2 FROM users WHERE username='ada';").await;
    let csrf = owner.get("/api/app/me").await.json()["csrf"].as_str().unwrap().to_owned();
    let other_csrf = other.get("/api/app/me").await.json()["csrf"].as_str().unwrap().to_owned();
    let endpoint = "/api/app/projects/repository";
    let detail = "/api/app/project?name=ada%2Frepo";
    let repo = "https://git.example.test/group/subgroup/actual-project";
    let payload = |url: &str, csrf: &str| json!({"name": "ada/repo", "csrf": csrf, "url": url});
    assert_eq!(owner.get(detail).await.json()["repo_suggested"], true);
    assert_eq!(send_json(&other, endpoint, payload(repo, &other_csrf), &app.url).await.status, StatusCode::NOT_FOUND);
    assert_eq!(send_json(&owner, endpoint, payload(repo, "wrong"), &app.url).await.status, StatusCode::FORBIDDEN);
    assert_eq!(send_json(&owner, endpoint, payload(repo, &csrf), "https://elsewhere.example").await.status, StatusCode::FORBIDDEN);
    assert_eq!(send_json(&owner, endpoint, payload("https://username:token@example.test/repo", &csrf), &app.url).await.status, StatusCode::BAD_REQUEST);
    let r = send_json(&owner, endpoint, payload(repo, &csrf), &app.url).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(r.json(), json!({"repo_url": repo, "repo_suggested": false}));
    let rows = owner.get("/api/app/projects").await.json();
    assert_eq!(row(&rows, "ada/repo")["repo_url"], repo);
    assert_eq!(owner.get(detail).await.json()["repo_url"], repo);
    let public = anon.get("/api/app/profile/project?username=ada&name=ada%2Frepo").await;
    assert_eq!(public.status, StatusCode::OK);
    assert!(!public.body.contains(repo));

    let deleted = send_json(&owner, endpoint, payload("", &csrf), &app.url).await;
    assert_eq!(deleted.status, StatusCode::OK);
    assert_eq!(owner.get(detail).await.json()["repo_url"], Value::Null);
    assert_eq!(row(&owner.get("/api/app/projects").await.json(), "ada/repo")["repo_url"], Value::Null);
    app.finish().await;
}

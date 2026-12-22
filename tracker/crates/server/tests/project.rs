mod common;

use axum::http::{Method, StatusCode};
use common::{upload, user_id, Browser, Chain, TestApp};
use parallax_core::event::{Event, Kind};
use parallax_server::util::now;
use serde_json::Value;

const SHA_A: &str = "abc1234def5678abc1234def5678abc1234def56";
const SHA_B: &str = "bbbbbbb1111111111111111111111111111111aa";
const SHA_C: &str = "ccccccc2222222222222222222222222222222bb";

fn commit(sha: &str, files: u32, added: u32, removed: u32) -> Kind {
    Kind::Commit { sha: sha.into(), files, added, removed, authored: None, committed: None, via: None, changes: vec![], replaces: None, not_before: None }
}

async fn project_user(app: &TestApp, b: &mut Browser<'_>) -> (String, i64) {
    b.sign_in("Ada Lovelace", "ada@example.com").await;
    let token = b.pair("ada-laptop").await;
    let t = now();
    let mut chain = Chain::default();
    chain.prompt(t - 3900.0, Some("ada/site"), "claude-code");
    chain.reply(t - 3800.0, Some("ada/site"), "claude-code");
    chain.editing("ada/site", t - 3600.0, t - 2400.0);
    chain.push(t - 2300.0, Some("ada/site"), commit(SHA_A, 3, 12, 4));
    chain.push(t - 2200.0, Some("ada/site"), commit(SHA_B, 1, 1, 0));
    assert_eq!(upload(app, &token, chain.take()).await.status, StatusCode::OK);
    (token, user_id(app, "ada").await)
}

fn public_project(name: &str) -> String {
    format!("/api/app/profile/project?username=ada&name={}", name.replace('/', "%2F").replace(' ', "%20"))
}

fn own_project(name: &str) -> String {
    format!("/api/app/project?name={}", name.replace('/', "%2F").replace(' ', "%20"))
}

#[tokio::test]
async fn a_project_has_its_numbers_commits_and_links() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    project_user(&app, &mut ada).await;

    let page = ada.get(&own_project("ada/site")).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    let body = page.json();
    assert_eq!(body["name"], "ada/site");
    assert_eq!(body["repo_url"], "https://github.com/ada/site");
    assert_eq!(body["hidden"], false);
    assert!(body["total_counted_s"].as_f64().unwrap() >= 1200.0, "{}", page.body);
    assert_eq!(body["commit_count"], 2);
    let commits = body["commits"].as_array().unwrap();
    let shorts: Vec<&str> = commits.iter().map(|c| c["short"].as_str().unwrap()).collect();
    assert!(shorts.contains(&"abc1234") && shorts.contains(&"bbbbbbb"), "{shorts:?}");
    let first = commits.iter().find(|c| c["short"] == "abc1234").unwrap();
    assert_eq!((first["files"].as_i64(), first["added"].as_i64(), first["removed"].as_i64()), (Some(3), Some(12), Some(4)));
    assert_eq!(first["url"], "https://github.com/ada/site/commit/abc1234def5678abc1234def5678abc1234def56");
    assert!(body["classes"].as_array().unwrap().iter().any(|c| c["id"] == "editing"));

    let public = app.browser().get(&public_project("ada/site")).await;
    assert_eq!(public.status, StatusCode::OK, "{}", public.body);
    assert_eq!(public.json()["name"], "ada/site");
    app.finish().await;
}

#[tokio::test]
async fn project_visibility_follows_the_profile_and_the_hidden_flag() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    project_user(&app, &mut ada).await;
    let mut visitor = app.browser();

    for (public, hidden, visitor_sees) in [(true, false, true), (true, true, false), (false, false, false), (false, true, false)] {
        app.exec(&format!("UPDATE users SET is_public = {public}")).await;
        app.exec(&format!("UPDATE projects SET hidden = {hidden}")).await;
        for name in ["ada/site", "ada%2Fsite"] {
            let path = format!("/api/app/profile/project?username=ada&name={name}");
            let seen = visitor.get(&path).await;
            assert_eq!(seen.status == StatusCode::OK, visitor_sees, "visitor, public={public} hidden={hidden} {name}");
            if !visitor_sees {
                assert_eq!(seen.status, StatusCode::NOT_FOUND);
                assert!(!seen.body.contains("ada/site"), "{}", seen.body);
            }
            let own = ada.get(&path).await;
            assert_eq!(own.status, StatusCode::OK, "owner, public={public} hidden={hidden} {name}");
        }
        let dashboard = ada.get(&own_project("ada/site")).await.json();
        assert_eq!(dashboard["hidden"], hidden, "the owner's page says whether the project is hidden");
    }
    app.exec("UPDATE users SET is_public = true").await;
    app.exec("UPDATE projects SET hidden = false").await;
    for path in [public_project("nope/nothing"), public_project("Other"), "/api/app/profile/project?username=nobody&name=ada%2Fsite".to_string()] {
        assert_eq!(visitor.get(&path).await.status, StatusCode::NOT_FOUND, "{path}");
    }
    app.exec("UPDATE users SET trust = 'banned'").await;
    for path in ["/api/app/profile?username=ada".to_string(), public_project("ada/site")] {
        assert_eq!(visitor.get(&path).await.status, StatusCode::NOT_FOUND, "public banned profile route {path}");
        assert_eq!(ada.get(&path).await.status, StatusCode::NOT_FOUND, "signed-in banned profile route {path}");
    }
    app.finish().await;
}

#[tokio::test]
async fn owners_can_hide_and_show_a_project() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    project_user(&app, &mut ada).await;
    let mut visitor = app.browser();
    assert_eq!(visitor.get(&public_project("ada/site")).await.status, StatusCode::OK);

    let csrf = ada.csrf().await;
    let hide = ada.post("/settings/projects", &[("csrf", &csrf), ("project", "ada/site"), ("hidden", "1"), ("next", "/app/project/?name=ada%2Fsite")]).await;
    assert_eq!((hide.status, hide.location().as_str()), (StatusCode::SEE_OTHER, "/app/project/?name=ada%2Fsite"));
    assert_eq!(visitor.get(&public_project("ada/site")).await.status, StatusCode::NOT_FOUND);
    assert_eq!(ada.get(&own_project("ada/site")).await.json()["hidden"], true);

    let csrf = ada.csrf().await;
    let show = ada.post("/settings/projects", &[("csrf", &csrf), ("project", "ada/site"), ("hidden", "0"), ("next", "/app/project/?name=ada%2Fsite")]).await;
    assert_eq!(show.status, StatusCode::SEE_OTHER);
    assert_eq!(visitor.get(&public_project("ada/site")).await.status, StatusCode::OK);

    let off_site = ada.post("/settings/projects", &[("csrf", &csrf), ("project", "ada/site"), ("hidden", "0"), ("next", "//evil.example")]).await;
    assert_eq!(off_site.location(), "/me");
    let settings = ada.post("/settings/projects", &[("csrf", &csrf), ("project", "ada/site"), ("hidden", "0")]).await;
    assert_eq!(settings.location(), "/settings?done=project");
    app.finish().await;
}

#[tokio::test]
async fn project_ids_with_odd_characters_have_pages_too() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada Lovelace", "ada@example.com").await;
    let token = ada.pair("laptop").await;
    let t = now();
    let mut chain = Chain::default();
    chain.editing("gitlab.com/ada/my-app", t - 3600.0, t - 3000.0);
    chain.editing("my folder", t - 2900.0, t - 2400.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    for name in ["gitlab.com/ada/my-app", "my folder"] {
        let own = ada.get(&own_project(name)).await;
        assert_eq!(own.status, StatusCode::OK, "{name}: {}", own.body);
        assert_eq!(own.json()["name"], name);
        let public = app.browser().get(&public_project(name)).await;
        assert_eq!(public.status, StatusCode::OK, "{name}: {}", public.body);
        assert_eq!(public.json()["name"], name);
    }
    let folder = ada.get(&own_project("my folder")).await.json();
    assert!(folder["repo_url"].is_null(), "{folder}");
    let app_repo = ada.get(&own_project("gitlab.com/ada/my-app")).await.json();
    assert_eq!(app_repo["repo_url"], "https://gitlab.com/ada/my-app");
    assert_eq!(app_repo["commit_count"], 0);
    app.finish().await;
}

type Stored = (String, String, i32, i32, i32, bool);

async fn stored(app: &TestApp, uid: i64) -> Vec<Stored> {
    let c = app.st.pool.get().await.unwrap();
    c.query("SELECT sha, project, files, added, removed, verified FROM commits WHERE user_id = $1 ORDER BY sha", &[&uid])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4), r.get(5)))
        .collect()
}

fn rechain(events: Vec<Value>, head: &str) -> Vec<Value> {
    let mut prev = head.to_string();
    events
        .into_iter()
        .map(|v| {
            let mut e: Event = serde_json::from_value(v).unwrap();
            e.seal(&prev);
            prev = e.hash.clone();
            serde_json::to_value(&e).unwrap()
        })
        .collect()
}

#[tokio::test]
async fn commits_are_stored_once_across_uploads() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    let (token, uid) = project_user(&app, &mut ada).await;
    let first = stored(&app, uid).await;
    assert_eq!(first.len(), 2);
    assert_eq!(first[0], (SHA_A.to_string(), "ada/site".to_string(), 3, 12, 4, false));

    let t = now();
    let mut chain = Chain::default();
    chain.push(t - 100.0, Some("ada/site"), commit(SHA_A, 9, 99, 99));
    chain.push(t - 90.0, Some("ada/site"), commit(SHA_C, 2, 5, 5));
    chain.push(t - 80.0, Some("ada/site"), commit(&SHA_B.to_uppercase(), 7, 7, 7));
    chain.push(t - 70.0, Some("ada/site"), commit("nothex!", 1, 1, 1));
    chain.push(t - 60.0, None, commit("dddddddd", 1, 1, 1));
    let head: Option<String> = {
        let c = app.st.pool.get().await.unwrap();
        c.query_one("SELECT head FROM devices WHERE user_id = $1", &[&uid]).await.unwrap().get(0)
    };
    let events = rechain(chain.take(), &head.unwrap());
    assert_eq!(upload(&app, &token, events).await.status, StatusCode::OK);

    let after = stored(&app, uid).await;
    assert_eq!(after.len(), 3, "{after:?}");
    assert_eq!(after[0], first[0], "the first copy of a commit is kept");
    assert!(after.iter().all(|r| !r.5 && r.1 == "ada/site"));
    assert!(after.iter().any(|r| r.0 == SHA_C));
    let me = app.api(Method::GET, "/api/v1/device/me", None, Some(&token)).await;
    assert_eq!(me.status, StatusCode::OK);
    app.finish().await;
}

#[tokio::test]
async fn a_project_without_data_still_has_a_page() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada Lovelace", "ada@example.com").await;
    let uid = user_id(&app, "ada").await;
    app.exec(&format!("INSERT INTO projects (user_id, id, first_seen, last_seen) VALUES ({uid}, 'ada/empty', 1700000000, 1700000100)")).await;
    let own = ada.get(&own_project("ada/empty")).await;
    assert_eq!(own.status, StatusCode::OK, "{}", own.body);
    let body = own.json();
    assert_eq!((body["total_counted_s"].as_f64(), body["commit_count"].as_i64(), body["first_seen"].as_f64()), (Some(0.0), Some(0), Some(1_700_000_000.0)));
    assert_eq!(body["commits"], serde_json::json!([]));
    let public = app.browser().get(&public_project("ada/empty")).await;
    assert_eq!(public.status, StatusCode::OK, "{}", public.body);
    assert!(public.json()["first_seen"].as_str().unwrap().starts_with("2023-11-14"), "{}", public.body);
    app.finish().await;
}

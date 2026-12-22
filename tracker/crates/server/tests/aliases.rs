mod common;

use std::collections::BTreeMap;

use axum::http::{Method, StatusCode};
use common::{day_seconds, upload, user_id, Browser, Chain, TestApp};
use parallax_core::event::{Kind, Via};
use parallax_server::util::now;

const SHA_A: &str = "abc1234def5678abc1234def5678abc1234def56";
const SHA_B: &str = "bbbbbbb1111111111111111111111111111111aa";

fn commit(sha: &str, via: Option<Via>) -> Kind {
    Kind::Commit { sha: sha.into(), files: 2, added: 5, removed: 1, authored: None, committed: None, via, changes: vec![], replaces: None, not_before: None }
}

fn alias(from: &str) -> Kind {
    Kind::ProjectAlias { from: from.into() }
}

async fn by_project(app: &TestApp, uid: i64) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for (_, project, class, secs) in day_seconds(app, uid).await {
        if class != "agent" {
            *out.entry(project).or_insert(0.0) += secs;
        }
    }
    out
}

async fn ada(app: &TestApp, b: &mut Browser<'_>) -> (String, i64) {
    b.sign_in("Ada Lovelace", "ada@example.com").await;
    let token = b.pair("ada-laptop").await;
    (token, user_id(app, "ada").await)
}

async fn total(app: &TestApp, path: &str) -> i64 {
    let r = app.api(Method::GET, path, None, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    r.json()["total_seconds"].as_i64().unwrap()
}

#[tokio::test]
async fn a_device_alias_moves_the_rollups_to_the_new_id() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let (token, uid) = ada(&app, &mut b).await;
    let t = now();
    let mut chain = Chain::default();
    chain.editing("ai-tracking", t - 7200.0, t - 6000.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    let before = by_project(&app, uid).await;
    assert_eq!(before.keys().collect::<Vec<_>>(), ["ai-tracking"]);

    chain.push(t - 5900.0, Some("example/parallax"), alias("ai-tracking"));
    chain.editing("example/parallax", t - 5800.0, t - 5200.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    let after = by_project(&app, uid).await;
    assert_eq!(after.keys().collect::<Vec<_>>(), ["example/parallax"]);
    assert!(after["example/parallax"] > before["ai-tracking"]);

    assert!(app.count("SELECT count(*) FROM spans WHERE user_id = $1 AND project = 'ai-tracking'", uid).await > 0, "spans keep the id they were recorded with");
    assert!(app.count("SELECT count(*) FROM events e JOIN devices d ON d.id = e.device_id WHERE d.user_id = $1 AND e.project = 'ai-tracking'", uid).await > 0);
    assert_eq!(app.count("SELECT count(*) FROM project_links WHERE user_id = $1 AND source = 'device'", uid).await, 1);
    app.finish().await;
}

#[tokio::test]
async fn a_later_rename_moves_everything_again() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let (token, uid) = ada(&app, &mut b).await;
    let t = now();
    let mut chain = Chain::default();
    chain.editing("ai-tracking", t - 9000.0, t - 8400.0);
    chain.push(t - 8300.0, Some("example/aitrack"), alias("ai-tracking"));
    chain.editing("example/aitrack", t - 8200.0, t - 7600.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    assert_eq!(by_project(&app, uid).await.keys().collect::<Vec<_>>(), ["example/aitrack"]);

    chain.push(t - 7500.0, Some("example/parallax"), alias("example/aitrack"));
    chain.editing("example/parallax", t - 7400.0, t - 6800.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    let all = by_project(&app, uid).await;
    assert_eq!(all.keys().collect::<Vec<_>>(), ["example/parallax"]);
    let mut aliases: Vec<(String, String)> = {
        let c = app.st.pool.get().await.unwrap();
        c.query("SELECT alias, canonical FROM project_aliases WHERE user_id = $1 ORDER BY alias", &[&uid])
            .await
            .unwrap()
            .iter()
            .map(|r| (r.get(0), r.get(1)))
            .collect()
    };
    aliases.sort();
    assert_eq!(
        aliases,
        [("ai-tracking".to_string(), "example/parallax".to_string()), ("example/aitrack".to_string(), "example/parallax".to_string())]
    );
    app.finish().await;
}

#[tokio::test]
async fn renaming_back_makes_the_old_id_canonical_again() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let (token, uid) = ada(&app, &mut b).await;
    let t = now();
    let mut chain = Chain::default();
    chain.editing("a/one", t - 9000.0, t - 8400.0);
    chain.push(t - 8300.0, Some("a/two"), alias("a/one"));
    chain.editing("a/two", t - 8200.0, t - 7600.0);
    chain.push(t - 7500.0, Some("a/one"), alias("a/two"));
    chain.editing("a/one", t - 7400.0, t - 6800.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    assert_eq!(by_project(&app, uid).await.keys().collect::<Vec<_>>(), ["a/one"]);
    assert_eq!(app.count("SELECT count(*) FROM project_aliases WHERE user_id = $1 AND alias = 'a/two' AND canonical = 'a/one'", uid).await, 1);
    assert_eq!(app.count("SELECT count(*) FROM project_aliases WHERE user_id = $1 AND alias = 'a/one'", uid).await, 0);
    app.finish().await;
}

#[tokio::test]
async fn the_read_api_follows_aliases_both_ways() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let (token, uid) = ada(&app, &mut b).await;
    let t = now();
    let mut chain = Chain::default();
    chain.editing("ai-tracking", t - 7200.0, t - 6000.0);
    chain.push(t - 5900.0, Some("example/parallax"), alias("ai-tracking"));
    chain.editing("example/parallax", t - 5800.0, t - 5200.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);

    let all = total(&app, "/api/v1/users/ada/stats?total_seconds=true").await;
    assert!(all > 0);
    assert_eq!(total(&app, "/api/v1/users/ada/stats?total_seconds=true&filter_by_project=example%2Fparallax").await, all);
    assert_eq!(total(&app, "/api/v1/users/ada/stats?total_seconds=true&filter_by_project=ai-tracking").await, all);

    let list = app.api(Method::GET, "/api/v1/users/ada/projects", None, None).await.json();
    assert_eq!(list["projects"], serde_json::json!(["example/parallax"]));
    let one = app.api(Method::GET, "/api/v1/users/ada/project/ai-tracking", None, None).await;
    assert_eq!(one.status, StatusCode::OK, "{}", one.body);
    assert_eq!(one.json()["name"], "example/parallax");
    assert_eq!(one.json()["total_seconds"].as_i64().unwrap(), all);
    let details = app.api(Method::GET, "/api/v1/users/ada/projects/details?projects=ai-tracking,example/parallax", None, None).await.json();
    assert_eq!(details["projects"].as_array().unwrap().len(), 1);
    let key = parallax_server::accounts::new_editor_key(&app.st, uid).await.unwrap();
    let spans = app.api(Method::GET, "/api/v1/users/ada/heartbeats/spans?project=ai-tracking", None, Some(&key)).await.json();
    assert!(!spans["spans"].as_array().unwrap().is_empty());
    app.finish().await;
}

#[tokio::test]
async fn a_commit_seen_under_both_ids_counts_once() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let (token, _) = ada(&app, &mut b).await;
    let t = now();
    let mut chain = Chain::default();
    chain.editing("ai-tracking", t - 7200.0, t - 6600.0);
    chain.push(t - 6500.0, Some("ai-tracking"), commit(SHA_A, Some(Via::Commit)));
    chain.push(t - 5900.0, Some("example/parallax"), alias("ai-tracking"));
    chain.push(t - 5800.0, Some("example/parallax"), commit(SHA_A, Some(Via::Arrived)));
    chain.push(t - 5700.0, Some("example/parallax"), commit(SHA_B, Some(Via::Commit)));
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);

    let page = b.get("/api/app/project?name=example%2Fparallax").await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    let project = page.json();
    assert_eq!(project["commit_count"], 2, "{}", page.body);
    let commits = project["commits"].as_array().unwrap();
    assert_eq!(commits.iter().filter(|c| c["short"] == "abc1234").count(), 1, "{}", page.body);
    app.finish().await;
}

#[tokio::test]
async fn a_project_asked_for_by_an_alias_is_answered_under_the_canonical_name() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let (token, _) = ada(&app, &mut b).await;
    let t = now();
    let mut chain = Chain::default();
    chain.editing("legacy-project", t - 7200.0, t - 6600.0);
    chain.push(t - 6500.0, Some("example/parallax"), alias("legacy-project"));
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);

    let by_alias = app.browser().get("/api/app/profile/project?username=ada&name=legacy-project").await;
    assert_eq!(by_alias.status, StatusCode::OK, "{}", by_alias.body);
    assert_eq!(by_alias.json()["name"], "example/parallax");
    let canonical = app.browser().get("/api/app/profile/project?username=ada&name=example%2Fparallax").await;
    assert_eq!(canonical.status, StatusCode::OK, "{}", canonical.body);
    assert_eq!(canonical.json()["name"], "example/parallax");
    let own = b.get("/api/app/profile?username=ada").await.json();
    let names: Vec<&str> = own["projects"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"example/parallax") && !names.contains(&"legacy-project"), "{names:?}");
    app.finish().await;
}

#[tokio::test]
async fn a_hidden_alias_hides_the_canonical_project() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let (token, _) = ada(&app, &mut b).await;
    let t = now();
    let mut chain = Chain::default();
    chain.editing("secret", t - 7200.0, t - 6600.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    let page = b.get("/settings").await;
    let hide = b.post("/settings/projects", &[("csrf", &page.csrf()), ("project", "secret"), ("hidden", "1")]).await;
    assert_eq!(hide.status, StatusCode::SEE_OTHER);

    chain.push(t - 6500.0, Some("example/public-name"), alias("secret"));
    chain.editing("example/public-name", t - 6400.0, t - 5800.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);

    let project = |name: &str| format!("/api/app/profile/project?username=ada&name={}", name.replace('/', "%2F"));
    let mut visitor = app.browser();
    assert_eq!(visitor.get(&project("example/public-name")).await.status, StatusCode::NOT_FOUND);
    let hidden = visitor.get(&project("secret")).await;
    assert_eq!(hidden.status, StatusCode::NOT_FOUND);
    assert!(hidden.json().is_object(), "{}", hidden.body);
    let list = app.api(Method::GET, "/api/v1/users/ada/projects", None, None).await.json();
    assert_eq!(list["projects"], serde_json::json!([]));
    let profile = visitor.get("/api/app/profile?username=ada").await;
    assert!(!profile.body.contains("public-name") && profile.body.contains("Private projects"), "{}", profile.body);
    assert_eq!(b.get(&project("example/public-name")).await.status, StatusCode::OK);

    let page = b.get("/settings").await;
    b.post("/settings/projects", &[("csrf", &page.csrf()), ("project", "example/public-name"), ("hidden", "0")]).await;
    assert_eq!(visitor.get(&project("example/public-name")).await.status, StatusCode::OK);
    app.finish().await;
}

async fn two_projects(app: &TestApp, token: &str, chain: &mut Chain) {
    let t = now();
    chain.editing("ai-tracking", t - 9000.0, t - 8400.0);
    chain.editing("example/parallax", t - 7200.0, t - 6600.0);
    assert_eq!(upload(app, token, chain.take()).await.status, StatusCode::OK);
}

#[tokio::test]
async fn merging_and_unmerging_in_settings_moves_the_rollups_and_is_audited() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let (token, uid) = ada(&app, &mut b).await;
    let mut chain = Chain::default();
    two_projects(&app, &token, &mut chain).await;
    let before = by_project(&app, uid).await;
    assert_eq!(before.len(), 2);

    let page = b.get("/settings").await;
    assert!(page.body.contains("action=\"/settings/projects/merge\"") && !page.body.contains("Unmerge"), "{}", page.body);
    let csrf = page.csrf();

    let denied = b.post("/settings/projects/merge", &[("csrf", "nope"), ("from", "ai-tracking"), ("into", "example/parallax")]).await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    assert_eq!(by_project(&app, uid).await, before);

    let merged = b.post("/settings/projects/merge", &[("csrf", &csrf), ("from", "ai-tracking"), ("into", "example/parallax")]).await;
    assert_eq!(merged.status, StatusCode::OK, "{}", merged.body);
    assert!(merged.body.contains("Merged. Time from ai-tracking now counts toward example/parallax."), "{}", merged.body);
    assert!(merged.body.contains("action=\"/settings/projects/unmerge\"") && merged.body.contains("Unmerge"));
    let after = by_project(&app, uid).await;
    assert_eq!(after.keys().collect::<Vec<_>>(), ["example/parallax"]);
    assert!((after["example/parallax"] - (before["ai-tracking"] + before["example/parallax"])).abs() < 1e-6);
    let api = total(&app, "/api/v1/users/ada/stats?total_seconds=true&filter_by_project=example%2Fparallax").await;
    assert!((api as f64 - after["example/parallax"]).abs() <= 1.0, "{api} vs {}", after["example/parallax"]);
    assert_eq!(app.count("SELECT count(*) FROM audit_log WHERE action = 'project.merge' AND actor_id = $1 AND target_user_id = $1 AND detail->>'from' = 'ai-tracking' AND detail->>'into' = 'example/parallax'", uid).await, 1);

    let unmerged = b.post("/settings/projects/unmerge", &[("csrf", &csrf), ("alias", "ai-tracking")]).await;
    assert_eq!(unmerged.status, StatusCode::OK, "{}", unmerged.body);
    assert!(unmerged.body.contains("Unmerged. ai-tracking is its own project again."), "{}", unmerged.body);
    assert_eq!(by_project(&app, uid).await, before);
    assert_eq!(app.count("SELECT count(*) FROM audit_log WHERE action = 'project.unmerge' AND actor_id = $1 AND detail->>'from' = 'ai-tracking'", uid).await, 1);
    assert_eq!(app.count("SELECT count(*) FROM project_aliases WHERE user_id = $1", uid).await, 0);
    assert_eq!(app.count("SELECT count(*) FROM project_links WHERE user_id = $1 AND source = 'split'", uid).await, 1);

    let again = b.post("/settings/projects/merge", &[("csrf", &csrf), ("from", "ai-tracking"), ("into", "example/parallax")]).await;
    assert_eq!(again.status, StatusCode::OK);
    assert_eq!(by_project(&app, uid).await.keys().collect::<Vec<_>>(), ["example/parallax"]);
    app.finish().await;
}

#[tokio::test]
async fn a_device_link_after_an_unmerge_applies_again() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let (token, uid) = ada(&app, &mut b).await;
    let mut chain = Chain::default();
    two_projects(&app, &token, &mut chain).await;
    let csrf = b.csrf().await;
    b.post("/settings/projects/merge", &[("csrf", &csrf), ("from", "ai-tracking"), ("into", "example/parallax")]).await;
    b.post("/settings/projects/unmerge", &[("csrf", &csrf), ("alias", "ai-tracking")]).await;
    assert_eq!(by_project(&app, uid).await.len(), 2);

    chain.push(now() + 30.0, Some("example/parallax"), alias("ai-tracking"));
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    assert_eq!(by_project(&app, uid).await.keys().collect::<Vec<_>>(), ["example/parallax"]);
    app.finish().await;
}

#[tokio::test]
async fn merge_requests_that_make_no_sense_are_refused() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let (token, uid) = ada(&app, &mut b).await;
    let mut chain = Chain::default();
    two_projects(&app, &token, &mut chain).await;
    let before = by_project(&app, uid).await;
    let csrf = b.csrf().await;

    for (from, into) in [("ai-tracking", "ai-tracking"), ("ai-tracking", "nowhere/at-all"), ("nowhere/at-all", "example/parallax"), ("Other", "example/parallax")] {
        let r = b.post("/settings/projects/merge", &[("csrf", &csrf), ("from", from), ("into", into)]).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{from} into {into}: {}", r.body);
    }
    let not_merged = b.post("/settings/projects/unmerge", &[("csrf", &csrf), ("alias", "ai-tracking")]).await;
    assert_eq!(not_merged.status, StatusCode::BAD_REQUEST);

    b.post("/settings/projects/merge", &[("csrf", &csrf), ("from", "ai-tracking"), ("into", "example/parallax")]).await;
    let into_alias = b.post("/settings/projects/merge", &[("csrf", &csrf), ("from", "example/parallax"), ("into", "ai-tracking")]).await;
    assert_eq!(into_alias.status, StatusCode::BAD_REQUEST, "{}", into_alias.body);
    assert_eq!(by_project(&app, uid).await.keys().collect::<Vec<_>>(), ["example/parallax"]);
    assert_ne!(by_project(&app, uid).await, before);
    assert_eq!(app.count("SELECT count(*) FROM audit_log WHERE action LIKE 'project.%' AND actor_id = $1", uid).await, 1);
    app.finish().await;
}

#[tokio::test]
async fn the_export_carries_the_links() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let (token, _) = ada(&app, &mut b).await;
    let mut chain = Chain::default();
    two_projects(&app, &token, &mut chain).await;
    let csrf = b.csrf().await;
    b.post("/settings/projects/merge", &[("csrf", &csrf), ("from", "ai-tracking"), ("into", "example/parallax")]).await;
    let export = b.get("/settings/export").await;
    let v = export.json();
    let links = v["project_links"].as_array().unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!((links[0]["from"].as_str(), links[0]["to"].as_str(), links[0]["source"].as_str()), (Some("ai-tracking"), Some("example/parallax"), Some("merge")));
    app.finish().await;
}

#[tokio::test]
async fn a_device_stops_adding_moves_at_the_cap() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let (token, uid) = ada(&app, &mut b).await;
    let cap = parallax_server::aliases::MAX_LINKS;
    app.exec(&format!(
        "INSERT INTO project_links (user_id, from_id, to_id, source, at)
         SELECT {uid}, 'old-' || i, 'new-' || i, 'device', 1 FROM generate_series(1, {}) i",
        cap - 1
    ))
    .await;
    let t = now();
    let mut chain = Chain::default();
    chain.push(t - 600.0, Some("b"), alias("a"));
    chain.push(t - 500.0, Some("d"), alias("c"));
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    assert_eq!(app.count("SELECT count(*) FROM project_links WHERE user_id = $1", uid).await, cap);
    assert_eq!(app.count("SELECT count(*) FROM project_links WHERE user_id = $1 AND from_id = 'a'", uid).await, 1);
    assert_eq!(app.count("SELECT count(*) FROM project_links WHERE user_id = $1 AND from_id = 'c'", uid).await, 0);
    app.finish().await;
}

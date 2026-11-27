mod common;

use std::collections::BTreeMap;

use axum::http::{Method, StatusCode};
use common::{day_seconds, upload, user_id, Browser, Chain, TestApp};
use parallax_core::event::{Kind, Via};
use parallax_server::util::now;

const SHA_A: &str = "abc1234def5678abc1234def5678abc1234def56";
const SHA_B: &str = "bbbbbbb1111111111111111111111111111111aa";

fn commit(sha: &str, via: Option<Via>) -> Kind {
    Kind::Commit { sha: sha.into(), files: 2, added: 5, removed: 1, authored: None, committed: None, via, changes: vec![], replaces: None }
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

// Explicit owner opt-in is separate from tracking. Alias tests which exercise
// public aggregates publish every constituent id so hidden aliases stay protected.
async fn share_projects(app: &TestApp, uid: i64) {
    let c = app.st.pool.get().await.unwrap();
    c.execute("UPDATE projects SET hidden = false WHERE user_id = $1", &[&uid]).await.unwrap();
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
    chain.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000014", t - 7200.0, t - 6000.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    let before = by_project(&app, uid).await;
    assert_eq!(before.keys().collect::<Vec<_>>(), ["project:v1:0000000000000000000000000000000000000000000000000000000000000014"]);

    chain.push(t - 5900.0, Some("project:v1:0000000000000000000000000000000000000000000000000000000000000019"), alias("project:v1:0000000000000000000000000000000000000000000000000000000000000014"));
    chain.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000019", t - 5800.0, t - 5200.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    let after = by_project(&app, uid).await;
    assert_eq!(after.keys().collect::<Vec<_>>(), ["project:v1:0000000000000000000000000000000000000000000000000000000000000019"]);
    assert!(after["project:v1:0000000000000000000000000000000000000000000000000000000000000019"] > before["project:v1:0000000000000000000000000000000000000000000000000000000000000014"]);

    assert!(app.count("SELECT count(*) FROM spans WHERE user_id = $1 AND project = 'project:v1:0000000000000000000000000000000000000000000000000000000000000014'", uid).await > 0, "spans keep the id they were recorded with");
    assert!(app.count("SELECT count(*) FROM events e JOIN devices d ON d.id = e.device_id WHERE d.user_id = $1 AND e.project = 'project:v1:0000000000000000000000000000000000000000000000000000000000000014'", uid).await > 0);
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
    chain.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000014", t - 9000.0, t - 8400.0);
    chain.push(t - 8300.0, Some("project:v1:0000000000000000000000000000000000000000000000000000000000000018"), alias("project:v1:0000000000000000000000000000000000000000000000000000000000000014"));
    chain.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000018", t - 8200.0, t - 7600.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    assert_eq!(by_project(&app, uid).await.keys().collect::<Vec<_>>(), ["project:v1:0000000000000000000000000000000000000000000000000000000000000018"]);

    chain.push(t - 7500.0, Some("project:v1:0000000000000000000000000000000000000000000000000000000000000019"), alias("project:v1:0000000000000000000000000000000000000000000000000000000000000018"));
    chain.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000019", t - 7400.0, t - 6800.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    let all = by_project(&app, uid).await;
    assert_eq!(all.keys().collect::<Vec<_>>(), ["project:v1:0000000000000000000000000000000000000000000000000000000000000019"]);
    let aliases: Vec<(String, String)> = {
        let c = app.st.pool.get().await.unwrap();
        c.query("SELECT alias, canonical FROM project_aliases WHERE user_id = $1 ORDER BY alias", &[&uid])
            .await
            .unwrap()
            .iter()
            .map(|r| (r.get(0), r.get(1)))
            .collect()
    };
    assert_eq!(
        aliases,
        [("project:v1:0000000000000000000000000000000000000000000000000000000000000014".to_string(), "project:v1:0000000000000000000000000000000000000000000000000000000000000019".to_string()), ("project:v1:0000000000000000000000000000000000000000000000000000000000000018".to_string(), "project:v1:0000000000000000000000000000000000000000000000000000000000000019".to_string())]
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
    chain.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000001", t - 9000.0, t - 8400.0);
    chain.push(t - 8300.0, Some("project:v1:0000000000000000000000000000000000000000000000000000000000000002"), alias("project:v1:0000000000000000000000000000000000000000000000000000000000000001"));
    chain.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000002", t - 8200.0, t - 7600.0);
    chain.push(t - 7500.0, Some("project:v1:0000000000000000000000000000000000000000000000000000000000000001"), alias("project:v1:0000000000000000000000000000000000000000000000000000000000000002"));
    chain.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000001", t - 7400.0, t - 6800.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    assert_eq!(by_project(&app, uid).await.keys().collect::<Vec<_>>(), ["project:v1:0000000000000000000000000000000000000000000000000000000000000001"]);
    assert_eq!(app.count("SELECT count(*) FROM project_aliases WHERE user_id = $1 AND alias = 'project:v1:0000000000000000000000000000000000000000000000000000000000000002' AND canonical = 'project:v1:0000000000000000000000000000000000000000000000000000000000000001'", uid).await, 1);
    assert_eq!(app.count("SELECT count(*) FROM project_aliases WHERE user_id = $1 AND alias = 'project:v1:0000000000000000000000000000000000000000000000000000000000000001'", uid).await, 0);
    app.finish().await;
}

#[tokio::test]
async fn the_read_api_follows_aliases_both_ways() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let (token, uid) = ada(&app, &mut b).await;
    let t = now();
    let mut chain = Chain::default();
    chain.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000014", t - 7200.0, t - 6000.0);
    chain.push(t - 5900.0, Some("project:v1:0000000000000000000000000000000000000000000000000000000000000019"), alias("project:v1:0000000000000000000000000000000000000000000000000000000000000014"));
    chain.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000019", t - 5800.0, t - 5200.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);

    share_projects(&app, uid).await;
    let all = total(&app, "/api/v1/users/ada/stats?total_seconds=true").await;
    assert!(all > 0);
    assert_eq!(total(&app, "/api/v1/users/ada/stats?total_seconds=true&filter_by_project=project%3Av1%3A0000000000000000000000000000000000000000000000000000000000000019").await, all);
    assert_eq!(total(&app, "/api/v1/users/ada/stats?total_seconds=true&filter_by_project=project:v1:0000000000000000000000000000000000000000000000000000000000000014").await, all);

    let list = app.api(Method::GET, "/api/v1/users/ada/projects", None, None).await.json();
    assert_eq!(list["projects"], serde_json::json!(["project:v1:0000000000000000000000000000000000000000000000000000000000000019"]));
    let one = app.api(Method::GET, "/api/v1/users/ada/project/project:v1:0000000000000000000000000000000000000000000000000000000000000014", None, None).await;
    assert_eq!(one.status, StatusCode::OK, "{}", one.body);
    assert_eq!(one.json()["name"], "project:v1:0000000000000000000000000000000000000000000000000000000000000019");
    assert_eq!(one.json()["total_seconds"].as_i64().unwrap(), all);
    let details = app.api(Method::GET, "/api/v1/users/ada/projects/details?projects=project:v1:0000000000000000000000000000000000000000000000000000000000000014,project:v1:0000000000000000000000000000000000000000000000000000000000000019", None, None).await.json();
    assert_eq!(details["projects"].as_array().unwrap().len(), 1);
    let key = parallax_server::accounts::new_editor_key(&app.st, uid).await.unwrap();
    let spans = app.api(Method::GET, "/api/v1/users/ada/heartbeats/spans?project=project:v1:0000000000000000000000000000000000000000000000000000000000000014", None, Some(&key)).await.json();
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
    chain.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000014", t - 7200.0, t - 6600.0);
    chain.push(t - 6500.0, Some("project:v1:0000000000000000000000000000000000000000000000000000000000000014"), commit(SHA_A, Some(Via::Commit)));
    chain.push(t - 5900.0, Some("project:v1:0000000000000000000000000000000000000000000000000000000000000019"), alias("project:v1:0000000000000000000000000000000000000000000000000000000000000014"));
    chain.push(t - 5800.0, Some("project:v1:0000000000000000000000000000000000000000000000000000000000000019"), commit(SHA_A, Some(Via::Arrived)));
    chain.push(t - 5700.0, Some("project:v1:0000000000000000000000000000000000000000000000000000000000000019"), commit(SHA_B, Some(Via::Commit)));
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);

    let page = b.get("/@ada/p/project%3Av1%3A0000000000000000000000000000000000000000000000000000000000000019").await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains("<span>Commits</span><b>2</b>"), "{}", page.body);
    assert_eq!(page.body.matches("<code>abc1234</code>").count(), 1);
    app.finish().await;
}

#[tokio::test]
async fn a_project_page_for_an_alias_redirects_to_the_canonical_one() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let (token, uid) = ada(&app, &mut b).await;
    let t = now();
    let mut chain = Chain::default();
    chain.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000014", t - 7200.0, t - 6600.0);
    chain.push(t - 6500.0, Some("project:v1:0000000000000000000000000000000000000000000000000000000000000019"), alias("project:v1:0000000000000000000000000000000000000000000000000000000000000014"));
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);

    share_projects(&app, uid).await;
    let moved = app.browser().get("/@ada/p/project%3Av1%3A0000000000000000000000000000000000000000000000000000000000000014").await;
    assert_eq!((moved.status, moved.location().as_str()), (StatusCode::SEE_OTHER, "/@ada/p/project%3Av1%3A0000000000000000000000000000000000000000000000000000000000000019"));
    let page = app.browser().get("/@ada/p/project%3Av1%3A0000000000000000000000000000000000000000000000000000000000000019").await;
    assert_eq!(page.status, StatusCode::OK);
    let me = b.get("/me").await;
    assert!(me.body.contains("href=\"/@ada/p/project%3Av1%3A0000000000000000000000000000000000000000000000000000000000000019\"") && !me.body.contains("/@ada/p/project%3Av1%3A0000000000000000000000000000000000000000000000000000000000000014"), "{}", me.body);
    app.finish().await;
}

#[tokio::test]
async fn a_hidden_alias_hides_the_canonical_project() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let (token, _) = ada(&app, &mut b).await;
    let t = now();
    let mut chain = Chain::default();
    chain.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000021", t - 7200.0, t - 6600.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    let page = b.get("/settings").await;
    let hide = b.post("/settings/projects", &[("csrf", &page.csrf()), ("project", "project:v1:0000000000000000000000000000000000000000000000000000000000000021"), ("hidden", "1")]).await;
    assert_eq!(hide.status, StatusCode::SEE_OTHER);

    chain.push(t - 6500.0, Some("project:v1:000000000000000000000000000000000000000000000000000000000000001a"), alias("project:v1:0000000000000000000000000000000000000000000000000000000000000021"));
    chain.editing("project:v1:000000000000000000000000000000000000000000000000000000000000001a", t - 6400.0, t - 5800.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);

    let mut visitor = app.browser();
    assert_eq!(visitor.get("/@ada/p/project%3Av1%3A000000000000000000000000000000000000000000000000000000000000001a").await.status, StatusCode::NOT_FOUND);
    assert_eq!(visitor.get("/@ada/p/project%3Av1%3A0000000000000000000000000000000000000000000000000000000000000021").await.status, StatusCode::NOT_FOUND);
    let list = app.api(Method::GET, "/api/v1/users/ada/projects", None, None).await.json();
    assert_eq!(list["projects"], serde_json::json!([]));
    let profile = visitor.get("/@ada").await;
    assert!(!profile.body.contains("public-name") && !profile.body.contains("project:v1:0000000000000000000000000000000000000000000000000000000000000021") && profile.body.contains("not chosen any public projects"), "{}", profile.body);
    assert_eq!(b.get("/@ada/p/project%3Av1%3A000000000000000000000000000000000000000000000000000000000000001a").await.status, StatusCode::OK);

    let page = b.get("/settings").await;
    b.post("/settings/projects", &[("csrf", &page.csrf()), ("project", "project:v1:000000000000000000000000000000000000000000000000000000000000001a"), ("hidden", "0")]).await;
    assert_eq!(visitor.get("/@ada/p/project%3Av1%3A000000000000000000000000000000000000000000000000000000000000001a").await.status, StatusCode::OK);
    app.finish().await;
}

async fn two_projects(app: &TestApp, token: &str, chain: &mut Chain) {
    let t = now();
    chain.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000014", t - 9000.0, t - 8400.0);
    chain.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000019", t - 7200.0, t - 6600.0);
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

    let denied = b.post("/settings/projects/merge", &[("csrf", "nope"), ("from", "project:v1:0000000000000000000000000000000000000000000000000000000000000014"), ("into", "project:v1:0000000000000000000000000000000000000000000000000000000000000019")]).await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    assert_eq!(by_project(&app, uid).await, before);

    let merged = b.post("/settings/projects/merge", &[("csrf", &csrf), ("from", "project:v1:0000000000000000000000000000000000000000000000000000000000000014"), ("into", "project:v1:0000000000000000000000000000000000000000000000000000000000000019")]).await;
    assert_eq!(merged.status, StatusCode::OK, "{}", merged.body);
    assert!(merged.body.contains("Merged. Time from project:v1:0000000000000000000000000000000000000000000000000000000000000014 now counts toward project:v1:0000000000000000000000000000000000000000000000000000000000000019."), "{}", merged.body);
    assert!(merged.body.contains("action=\"/settings/projects/unmerge\"") && merged.body.contains("Unmerge"));
    let after = by_project(&app, uid).await;
    assert_eq!(after.keys().collect::<Vec<_>>(), ["project:v1:0000000000000000000000000000000000000000000000000000000000000019"]);
    assert!((after["project:v1:0000000000000000000000000000000000000000000000000000000000000019"] - (before["project:v1:0000000000000000000000000000000000000000000000000000000000000014"] + before["project:v1:0000000000000000000000000000000000000000000000000000000000000019"])).abs() < 1e-6);
    share_projects(&app, uid).await;
    let api = total(&app, "/api/v1/users/ada/stats?total_seconds=true&filter_by_project=project%3Av1%3A0000000000000000000000000000000000000000000000000000000000000019").await;
    assert!((api as f64 - after["project:v1:0000000000000000000000000000000000000000000000000000000000000019"]).abs() <= 1.0, "{api} vs {}", after["project:v1:0000000000000000000000000000000000000000000000000000000000000019"]);
    assert_eq!(app.count("SELECT count(*) FROM audit_log WHERE action = 'project.merge' AND actor_id = $1 AND target_user_id = $1 AND detail->>'from' = 'project:v1:0000000000000000000000000000000000000000000000000000000000000014' AND detail->>'into' = 'project:v1:0000000000000000000000000000000000000000000000000000000000000019'", uid).await, 1);

    let unmerged = b.post("/settings/projects/unmerge", &[("csrf", &csrf), ("alias", "project:v1:0000000000000000000000000000000000000000000000000000000000000014")]).await;
    assert_eq!(unmerged.status, StatusCode::OK, "{}", unmerged.body);
    assert!(unmerged.body.contains("Unmerged. project:v1:0000000000000000000000000000000000000000000000000000000000000014 is its own project again."), "{}", unmerged.body);
    assert_eq!(by_project(&app, uid).await, before);
    assert_eq!(app.count("SELECT count(*) FROM audit_log WHERE action = 'project.unmerge' AND actor_id = $1 AND detail->>'from' = 'project:v1:0000000000000000000000000000000000000000000000000000000000000014'", uid).await, 1);
    assert_eq!(app.count("SELECT count(*) FROM project_aliases WHERE user_id = $1", uid).await, 0);
    assert_eq!(app.count("SELECT count(*) FROM project_links WHERE user_id = $1 AND source = 'split'", uid).await, 1);

    let again = b.post("/settings/projects/merge", &[("csrf", &csrf), ("from", "project:v1:0000000000000000000000000000000000000000000000000000000000000014"), ("into", "project:v1:0000000000000000000000000000000000000000000000000000000000000019")]).await;
    assert_eq!(again.status, StatusCode::OK);
    assert_eq!(by_project(&app, uid).await.keys().collect::<Vec<_>>(), ["project:v1:0000000000000000000000000000000000000000000000000000000000000019"]);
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
    b.post("/settings/projects/merge", &[("csrf", &csrf), ("from", "project:v1:0000000000000000000000000000000000000000000000000000000000000014"), ("into", "project:v1:0000000000000000000000000000000000000000000000000000000000000019")]).await;
    b.post("/settings/projects/unmerge", &[("csrf", &csrf), ("alias", "project:v1:0000000000000000000000000000000000000000000000000000000000000014")]).await;
    assert_eq!(by_project(&app, uid).await.len(), 2);

    chain.push(now() + 30.0, Some("project:v1:0000000000000000000000000000000000000000000000000000000000000019"), alias("project:v1:0000000000000000000000000000000000000000000000000000000000000014"));
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    assert_eq!(by_project(&app, uid).await.keys().collect::<Vec<_>>(), ["project:v1:0000000000000000000000000000000000000000000000000000000000000019"]);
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

    for (from, into) in [("project:v1:0000000000000000000000000000000000000000000000000000000000000014", "project:v1:0000000000000000000000000000000000000000000000000000000000000014"), ("project:v1:0000000000000000000000000000000000000000000000000000000000000014", "project:v1:000000000000000000000000000000000000000000000000000000000000001d"), ("project:v1:000000000000000000000000000000000000000000000000000000000000001d", "project:v1:0000000000000000000000000000000000000000000000000000000000000019"), ("Other", "project:v1:0000000000000000000000000000000000000000000000000000000000000019")] {
        let r = b.post("/settings/projects/merge", &[("csrf", &csrf), ("from", from), ("into", into)]).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{from} into {into}: {}", r.body);
    }
    let not_merged = b.post("/settings/projects/unmerge", &[("csrf", &csrf), ("alias", "project:v1:0000000000000000000000000000000000000000000000000000000000000014")]).await;
    assert_eq!(not_merged.status, StatusCode::BAD_REQUEST);

    b.post("/settings/projects/merge", &[("csrf", &csrf), ("from", "project:v1:0000000000000000000000000000000000000000000000000000000000000014"), ("into", "project:v1:0000000000000000000000000000000000000000000000000000000000000019")]).await;
    let into_alias = b.post("/settings/projects/merge", &[("csrf", &csrf), ("from", "project:v1:0000000000000000000000000000000000000000000000000000000000000019"), ("into", "project:v1:0000000000000000000000000000000000000000000000000000000000000014")]).await;
    assert_eq!(into_alias.status, StatusCode::BAD_REQUEST, "{}", into_alias.body);
    assert_eq!(by_project(&app, uid).await.keys().collect::<Vec<_>>(), ["project:v1:0000000000000000000000000000000000000000000000000000000000000019"]);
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
    b.post("/settings/projects/merge", &[("csrf", &csrf), ("from", "project:v1:0000000000000000000000000000000000000000000000000000000000000014"), ("into", "project:v1:0000000000000000000000000000000000000000000000000000000000000019")]).await;
    let export = b.get("/settings/export").await;
    let v = export.json();
    let links = v["project_links"].as_array().unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!((links[0]["from"].as_str(), links[0]["to"].as_str(), links[0]["source"].as_str()), (Some("project:v1:0000000000000000000000000000000000000000000000000000000000000014"), Some("project:v1:0000000000000000000000000000000000000000000000000000000000000019"), Some("merge")));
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
    assert_eq!(app.count(&format!("SELECT count(*) FROM project_links WHERE user_id = $1 AND from_id = '{}'", common::project_id("a")), uid).await, 1);
    assert_eq!(app.count(&format!("SELECT count(*) FROM project_links WHERE user_id = $1 AND from_id = '{}'", common::project_id("c")), uid).await, 0);
    app.finish().await;
}

mod common;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use common::{upload, user_id, Browser, Chain, TestApp};
use parallax_core::event::Kind;
use parallax_server::accounts;
use parallax_server::util::hash;
use serde_json::{json, Value};

const TABLES: &[&str] = &["web_sessions", "api_keys", "devices", "spans", "agent_spans", "user_days", "projects", "commits", "heartbeats"];

async fn editor_key(b: &mut Browser<'_>) -> String {
    let csrf = b.csrf().await;
    let page = b.post("/settings/key", &[("csrf", &csrf)]).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    let at = page.body.find("api_key = ").expect("key shown once") + "api_key = ".len();
    page.body[at..].split('<').next().unwrap().trim().to_string()
}

async fn heartbeat(app: &TestApp, key: &str, time: f64) -> StatusCode {
    post_heartbeat(app, key, json!({ "time": time, "entity": "/home/ada/acme/main.rs", "project": "acme", "language": "Rust" })).await
}

async fn post_heartbeat(app: &TestApp, key: &str, body: Value) -> StatusCode {
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/hackatime/v1/users/current/heartbeats")
        .header(header::AUTHORIZATION, format!("Bearer {key}"))
        .header(header::USER_AGENT, "wakatime/v1.102.1 (linux) go1.22.5 vscode/1.95.0 vscode-wakatime/24.6.2")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    app.send(req).await.status
}

async fn fill(app: &TestApp, b: &mut Browser<'_>) -> (String, String) {
    let token = b.pair("laptop").await;
    let mut chain = Chain::default();
    let t0 = 1_773_000_000.0;
    chain.editing("acme/app", t0, t0 + 600.0);
    chain.push(t0 + 610.0, Some("acme/app"), Kind::Commit { sha: "abc1234".into(), files: 2, added: 10, removed: 1, authored: None, committed: None, via: None, changes: vec![], replaces: None, not_before: None });
    chain.push(t0 + 620.0, Some("acme/app"), Kind::AgentStart { session: "s1".into() });
    chain.push(t0 + 900.0, Some("acme/app"), Kind::ReplyDone {
        session: "s1".into(),
        reply_words: 40,
        tools: 3,
        files_changed: 1,
        model: None,
    });
    let res = upload(app, &token, chain.take()).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let key = editor_key(b).await;
    assert_eq!(heartbeat(app, &key, t0 + 30.0).await, StatusCode::ACCEPTED);
    (token, key)
}

#[tokio::test]
async fn editor_keys_are_uuids_and_rotate() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    b.sign_in("Ada Lovelace", "ada@example.com").await;
    let first = editor_key(&mut b).await;
    assert_eq!(first.len(), 36);
    assert_eq!(first.matches('-').count(), 4);
    assert_eq!(heartbeat(&app, &first, 1_773_000_000.0).await, StatusCode::ACCEPTED);
    let second = editor_key(&mut b).await;
    assert_ne!(first, second);
    assert_eq!(heartbeat(&app, &first, 1_773_000_060.0).await, StatusCode::UNAUTHORIZED);
    assert_eq!(heartbeat(&app, &second, 1_773_000_060.0).await, StatusCode::ACCEPTED);
    let c = app.st.pool.get().await.unwrap();
    let audit = c.query("SELECT action, detail FROM audit_log WHERE action LIKE 'editor_key.%' ORDER BY id", &[]).await.unwrap();
    assert_eq!(audit.iter().map(|r| r.get::<_, String>(0)).collect::<Vec<_>>(), ["editor_key.create", "editor_key.rotate"]);
    assert_eq!(audit[0].get::<_, Value>(1)["prefix"], &first[..8]);
    assert_eq!(audit[1].get::<_, Value>(1)["prefix"], &second[..8]);
    assert!(audit.iter().all(|r| !r.get::<_, Value>(1).to_string().contains(&first) && !r.get::<_, Value>(1).to_string().contains(&second)));
    let settings = b.get("/settings").await;
    assert!(!settings.body.contains(&second), "keys are shown once");
    app.finish().await;
}

#[tokio::test]
async fn heartbeats_made_from_agent_logs_are_answered_and_not_kept() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    b.sign_in("Ada Lovelace", "ada@example.com").await;
    let key = editor_key(&mut b).await;
    let agent = json!({ "time": 1_773_000_000.0, "entity": "Claude 0505d47f", "type": "app", "category": "ai coding", "project": "acme", "ai_session": "0505d47f" });
    assert_eq!(post_heartbeat(&app, &key, agent).await, StatusCode::ACCEPTED);
    let beside = json!({ "time": 1_773_000_030.0, "entity": "/home/ada/acme/lib.rs", "type": "file", "category": "ai coding", "project": "acme" });
    assert_eq!(post_heartbeat(&app, &key, beside).await, StatusCode::ACCEPTED);
    assert_eq!(heartbeat(&app, &key, 1_773_000_060.0).await, StatusCode::ACCEPTED);
    let uid = user_id(&app, "ada").await;
    assert_eq!(app.count("SELECT count(*) FROM heartbeats WHERE user_id = $1", uid).await, 2, "the editor's own heartbeats stay, whatever their category");
    app.finish().await;
}

#[tokio::test]
async fn export_has_everything_and_no_secrets() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    b.sign_in("Ada Lovelace", "ada@example.com").await;
    let (token, key) = fill(&app, &mut b).await;
    let session = b.jar.get("parallax_session").unwrap().clone();

    let res = b.get("/settings/export").await;
    assert_eq!(res.status, StatusCode::OK);
    assert!(res.headers.get(header::CONTENT_DISPOSITION).unwrap().to_str().unwrap().contains("parallax-ada.json"));
    let v: Value = res.json();
    assert_eq!(v["format"], "parallax-export");
    assert_eq!(v["profile"]["username"], "ada");
    assert_eq!(v["profile"]["email"], "ada@example.com");
    for (section, min) in [("devices", 1), ("projects", 1), ("commits", 1), ("days", 1), ("spans", 1), ("agent_runtime", 1), ("heartbeats", 1), ("events", 14)] {
        let n = v[section].as_array().unwrap_or_else(|| panic!("{section} missing")).len();
        assert!(n >= min, "{section}: {n}");
    }
    assert_eq!(v["events"][0]["event"]["kind"], "focus");
    for secret in [token.as_str(), key.as_str(), session.as_str(), &hash(&token), &hash(&key), &hash(&session), "token_hash", "key_hash"] {
        assert!(!res.body.contains(secret), "export leaks {secret}");
    }

    let mut stranger = app.browser();
    let anon = stranger.get("/settings/export").await;
    assert_eq!(anon.status, StatusCode::SEE_OTHER);
    app.finish().await;
}

#[tokio::test]
async fn deleting_an_account_removes_every_row() {
    let app = TestApp::with(SELF_DELETE).await;
    let mut bea = app.browser();
    bea.sign_in("Bea Hacker", "bea@example.com").await;
    fill(&app, &mut bea).await;
    let mut b = app.browser();
    b.sign_in("Ada Lovelace", "ada@example.com").await;
    let (token, key) = fill(&app, &mut b).await;
    let uid = user_id(&app, "ada").await;
    let bea_id = user_id(&app, "bea").await;
    let c = app.st.pool.get().await.unwrap();
    let device: i64 = c.query_one("SELECT id FROM devices WHERE user_id = $1", &[&uid]).await.unwrap().get(0);
    c.execute("INSERT INTO review_notes (user_id, author_id, body) VALUES ($1, $2, 'note by deleted author')", &[&bea_id, &uid]).await.unwrap();
    c.execute("INSERT INTO audit_log (actor_id, action, target_user_id, detail) VALUES ($1, 'review.note', $2, '{}'::jsonb)", &[&uid, &bea_id]).await.unwrap();

    let csrf = b.csrf().await;
    let wrong = b.post("/settings/delete", &[("csrf", &csrf), ("confirm", "bea")]).await;
    assert_eq!(wrong.status, StatusCode::BAD_REQUEST);
    let res = b.post("/settings/delete", &[("csrf", &csrf), ("confirm", "ada")]).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert!(res.body.contains("Account deleted"));
    assert!(res.cookies().iter().any(|c| c.starts_with("parallax_session=;") && c.contains("Max-Age=0")));

    assert_eq!(app.count("SELECT count(*) FROM users WHERE id = $1", uid).await, 0);
    for t in TABLES {
        assert_eq!(app.count(&format!("SELECT count(*) FROM {t} WHERE user_id = $1"), uid).await, 0, "{t}");
        assert!(app.count(&format!("SELECT count(*) FROM {t} WHERE user_id = $1"), bea_id).await > 0, "{t} for bea");
    }
    let events: i64 = c.query_one("SELECT count(*) FROM events WHERE device_id = $1", &[&device]).await.unwrap().get(0);
    assert_eq!(events, 0);
    let audit = c
        .query_one("SELECT target_user_id, detail FROM audit_log WHERE action = 'account.delete'", &[])
        .await
        .unwrap();
    assert_eq!(audit.get::<_, Option<i64>>(0), None);
    assert_eq!(audit.get::<_, Value>(1)["user_id"], uid);
    assert_eq!(audit.get::<_, Value>(1)["target_username"], "ada");
    let actor_audit = c.query_one("SELECT actor_id, detail FROM audit_log WHERE action = 'review.note'", &[]).await.unwrap();
    assert_eq!(actor_audit.get::<_, Option<i64>>(0), None);
    assert_eq!(actor_audit.get::<_, Value>(1)["actor_username"], "ada");
    let retained_note = c.query_one(
        "SELECT COALESCE(u.username, 'deleted'), n.body, n.author_id FROM review_notes n LEFT JOIN users u ON u.id = n.author_id WHERE n.user_id = $1",
        &[&bea_id],
    ).await.unwrap();
    assert_eq!(retained_note.get::<_, String>(0), "deleted");
    assert_eq!(retained_note.get::<_, String>(1), "note by deleted author");
    assert_eq!(retained_note.get::<_, Option<i64>>(2), None);

    assert_eq!(b.get("/me").await.status, StatusCode::SEE_OTHER);
    assert_eq!(upload(&app, &token, Vec::new()).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(heartbeat(&app, &key, 1_773_000_000.0).await, StatusCode::UNAUTHORIZED);
    app.finish().await;
}

const SELF_DELETE: &[(&str, &str)] = &[("PARALLAX_SELF_DELETE", "1")];

#[tokio::test]
async fn settings_has_no_delete_unless_self_delete_is_on() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada Lovelace", "ada@example.com").await;
    let page = ada.get("/settings").await;
    assert!(page.body.contains("Download my data") && !page.body.contains("Delete account"), "{}", page.body);
    let csrf = ada.csrf().await;
    assert_eq!(ada.post("/settings/delete", &[("csrf", &csrf), ("confirm", "ada")]).await.status, StatusCode::NOT_FOUND);
    let id = user_id(&app, "ada").await;
    assert_eq!(app.count("SELECT count(*) FROM users WHERE id = $1", id).await, 1);
    accounts::delete(&app.st.pool, id).await.unwrap();
    assert_eq!(app.count("SELECT count(*) FROM users WHERE id = $1", id).await, 0);
    app.finish().await;
}

async fn delete_account(b: &mut Browser<'_>, username: &str) {
    let csrf = b.csrf().await;
    let res = b.post("/settings/delete", &[("csrf", &csrf), ("confirm", username)]).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
}

#[tokio::test]
async fn deleting_an_account_purges_departed_data_and_does_not_restore_review_notes() {
    let app = TestApp::with(SELF_DELETE).await;
    let mut bea = app.browser();
    bea.sign_in("Bea Hacker", "bea@example.com").await;
    let bea_id = user_id(&app, "bea").await;
    let mut ada = app.browser();
    ada.sign_in("Ada Lovelace", "ada@example.com").await;
    let old_id = user_id(&app, "ada").await;
    let c = app.st.pool.get().await.unwrap();
    c.execute("UPDATE users SET trust = 'banned' WHERE id = $1", &[&old_id]).await.unwrap();
    let sub: String = c.query_one("SELECT hca_sub FROM users WHERE id = $1", &[&old_id]).await.unwrap().get(0);
    for (author, body) in [(Some(bea_id), "first look"), (None, "second look")] {
        c.execute("INSERT INTO review_notes (user_id, author_id, body) VALUES ($1, $2, $3)", &[&old_id, &author, &body]).await.unwrap();
    }
    c.execute("INSERT INTO departed (hca_sub, trust, notes) VALUES ($1, 'banned', $2)", &[&sub, &json!([{"body":"old note body"}])]).await.unwrap();
    // Banned accounts no longer have an active session. Use the same deletion
    // service as the settings handler to check staff-side cleanup.
    assert_eq!(ada.get("/settings").await.status, StatusCode::SEE_OTHER);
    accounts::delete(&app.st.pool, old_id).await.unwrap();
    assert_eq!(app.count("SELECT count(*) FROM users WHERE id = $1", old_id).await, 0);
    assert_eq!(c.query_one("SELECT count(*) FROM departed", &[]).await.unwrap().get::<_, i64>(0), 0);

    let mut again = app.browser();
    again.sign_in("Ada Lovelace", "ada@example.com").await;
    let new_id = user_id(&app, "ada").await;
    assert_ne!(new_id, old_id);
    let trust: String = c.query_one("SELECT trust FROM users WHERE id = $1", &[&new_id]).await.unwrap().get(0);
    assert_eq!(trust, "unscored");
    assert_eq!(app.count("SELECT count(*) FROM review_notes WHERE user_id = $1", new_id).await, 0);
    assert_eq!(c.query_one("SELECT count(*) FROM departed", &[]).await.unwrap().get::<_, i64>(0), 0);
    assert_eq!(c.query_one("SELECT count(*) FROM audit_log WHERE action = 'trust.restore'", &[]).await.unwrap().get::<_, i64>(0), 0);

    app.browser().sign_in("Ada Lovelace", "ada@example.com").await;
    assert_eq!(app.count("SELECT count(*) FROM review_notes WHERE user_id = $1", new_id).await, 0, "signing in again does not restore deleted notes");
    app.finish().await;
}

#[tokio::test]
async fn deleting_an_ordinary_account_leaves_nothing_behind_to_restore() {
    let app = TestApp::with(SELF_DELETE).await;
    let mut ada = app.browser();
    ada.sign_in("Ada Lovelace", "ada@example.com").await;
    delete_account(&mut ada, "ada").await;
    let c = app.st.pool.get().await.unwrap();
    assert_eq!(c.query_one("SELECT count(*) FROM departed", &[]).await.unwrap().get::<_, i64>(0), 0);
    app.finish().await;
}

#[tokio::test]
async fn grant_sets_roles_and_audits() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada Lovelace", "ada@example.com").await;
    let mut bea = app.browser();
    bea.sign_in("Bea Hacker", "bea@example.com").await;

    assert_eq!(ada.get("/admin").await.status, StatusCode::NOT_FOUND);
    assert!(accounts::grant(&app.st.pool, None, "ada", "root", "cli").await.is_err());
    assert!(accounts::grant(&app.st.pool, None, "nobody", "admin", "cli").await.is_err());
    assert_eq!(accounts::grant(&app.st.pool, None, "Ada", "admin", "cli").await.unwrap(), "user");

    app.st.pool.get().await.unwrap().execute(
        "INSERT INTO devices (user_id, token_hash, name, os, last_seen_at, revoked_at)
         SELECT id, d.token, 'Test computer', 'linux', now() - d.age, d.revoked
         FROM users CROSS JOIN (VALUES
             ('recent', interval '1 day', NULL::timestamptz),
             ('old', interval '8 days', NULL::timestamptz),
             ('revoked', interval '1 day', now())
         ) AS d(token, age, revoked) WHERE username = 'ada'",
        &[],
    ).await.unwrap();
    let page = ada.get("/admin?q=bea").await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains(r#"data-metric="accounts">2<"#));
    assert!(page.body.contains(r#"data-metric="linked">2<"#));
    assert!(page.body.contains(r#"data-metric="recent">1<"#));
    assert!(page.body.contains(r#"data-metric="programs">0<"#));
    assert!(page.body.contains("bea"));
    let csrf = page.csrf();
    let res = ada.post("/admin/role", &[("csrf", &csrf), ("username", "bea"), ("role", "reviewer")]).await;
    assert!(res.status.is_redirection() || res.status.is_success(), "{} {}", res.status, res.body);
    let own = ada.post("/admin/role", &[("csrf", &csrf), ("username", "ada"), ("role", "user")]).await;
    assert!(own.status.is_client_error(), "{}", own.status);
    assert_eq!(bea.get("/admin").await.status, StatusCode::NOT_FOUND);
    let bea_csrf = bea.csrf().await;
    let res = bea.post("/admin/role", &[("csrf", &bea_csrf), ("username", "bea"), ("role", "admin")]).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    let ada_id = user_id(&app, "ada").await;
    let bea_id = user_id(&app, "bea").await;
    let c = app.st.pool.get().await.unwrap();
    let roles: Vec<(String, String)> =
        c.query("SELECT username, role FROM users ORDER BY username", &[]).await.unwrap().iter().map(|r| (r.get(0), r.get(1))).collect();
    assert_eq!(roles, vec![("ada".into(), "admin".into()), ("bea".into(), "reviewer".into())]);
    let rows = c
        .query("SELECT actor_id, action, target_user_id, detail FROM audit_log WHERE action = 'role.change' ORDER BY id", &[])
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get::<_, Option<i64>>(0), None);
    assert_eq!(rows[0].get::<_, Option<i64>>(2), Some(ada_id));
    assert_eq!(rows[0].get::<_, Value>(3), json!({ "from": "user", "to": "admin", "via": "cli" }));
    assert_eq!(rows[1].get::<_, Option<i64>>(0), Some(ada_id));
    assert_eq!(rows[1].get::<_, Option<i64>>(2), Some(bea_id));
    assert_eq!(rows[1].get::<_, Value>(3)["to"], "reviewer");
    assert_eq!(app.count("SELECT count(*) FROM audit_log WHERE action = 'admin.view' AND actor_id = $1", ada_id).await, 1);
    app.finish().await;
}

#[tokio::test]
async fn banned_admins_and_reviewers_cannot_use_staff_routes() {
    let app = TestApp::new().await;
    let mut admin = app.browser();
    admin.sign_in("Alice Admin", "alice@example.test").await;
    let admin_id = user_id(&app, "alice").await;
    accounts::grant(&app.st.pool, None, "alice", "admin", "test").await.unwrap();
    assert_eq!(admin.get("/admin").await.status, StatusCode::OK);
    let csrf = admin.csrf().await;
    app.st.pool.get().await.unwrap().execute("UPDATE users SET trust = 'banned' WHERE id = $1", &[&admin_id]).await.unwrap();
    assert_eq!(admin.get("/admin").await.status, StatusCode::SEE_OTHER);
    assert_eq!(admin.get("/staff/review").await.status, StatusCode::SEE_OTHER);
    assert_eq!(admin.get("/api/app/review").await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(admin.post("/admin/programs", &[("csrf", &csrf), ("slug", "nope"), ("name", "Nope")]).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(admin.post("/staff/review/@target/trust", &[("csrf", &csrf), ("trust", "banned"), ("reason", "test")]).await.status, StatusCode::UNAUTHORIZED);

    let mut reviewer = app.browser();
    reviewer.sign_in("Robin Reviewer", "robin@example.test").await;
    let reviewer_id = user_id(&app, "robin").await;
    accounts::grant(&app.st.pool, None, "robin", "reviewer", "test").await.unwrap();
    app.st.pool.get().await.unwrap().execute("UPDATE users SET trust = 'banned' WHERE id = $1", &[&reviewer_id]).await.unwrap();
    assert_eq!(reviewer.get("/staff/review").await.status, StatusCode::SEE_OTHER);
    assert_eq!(reviewer.get("/api/app/review").await.status, StatusCode::UNAUTHORIZED);
    app.finish().await;
}

async fn set_hide_projects(b: &mut Browser<'_>, on: bool) {
    let csrf = b.csrf().await;
    let mut form = vec![("csrf", csrf.as_str()), ("username", "ada"), ("timezone", "UTC"), ("is_public", "on")];
    if on {
        form.push(("hide_projects", "on"));
    }
    let res = b.post("/settings/profile", &form).await;
    assert_eq!(res.status, StatusCode::SEE_OTHER, "{}", res.body);
}

async fn editor_beat(app: &TestApp, key: &str, project: &str, ago: f64) {
    let time = parallax_server::util::now().floor() - ago;
    let body = json!({ "time": time, "entity": format!("/home/ada/{project}/main.rs"), "project": project });
    assert_eq!(post_heartbeat(app, key, body).await, StatusCode::ACCEPTED);
}

/// The project names a signed-out reader gets from the public read API, checked against its per-project routes.
async fn public_projects(app: &TestApp) -> Vec<String> {
    let mut visitor = app.browser();
    let names = |v: Value| -> Vec<String> {
        v["projects"].as_array().unwrap().iter().map(|p| p["name"].as_str().or(p.as_str()).unwrap().to_string()).collect()
    };
    let listed = names(visitor.get("/api/v1/users/ada/projects").await.json());
    let mut detailed = names(visitor.get("/api/v1/users/ada/projects/details").await.json());
    detailed.sort();
    assert_eq!(listed, detailed);
    for name in ["early", "late", "acme/late"] {
        let one = visitor.get(&format!("/api/v1/users/ada/project/{name}")).await.status;
        let expected = if listed.iter().any(|n| n == name) { StatusCode::OK } else { StatusCode::NOT_FOUND };
        assert_eq!(one, expected, "{name}");
    }
    listed
}

#[tokio::test]
async fn projects_seen_only_by_the_editor_follow_the_hide_preference() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    b.sign_in("Ada Lovelace", "ada@example.com").await;
    let key = editor_key(&mut b).await;
    set_hide_projects(&mut b, false).await;
    editor_beat(&app, &key, "early", 600.0).await;
    assert_eq!(public_projects(&app).await, ["early"], "shown while the preference is off");

    // Turning it on hides what the editor already reported, and what it reports next.
    set_hide_projects(&mut b, true).await;
    assert_eq!(public_projects(&app).await, Vec::<String>::new(), "enabling hides earlier editor projects");
    editor_beat(&app, &key, "acme/late", 500.0).await;
    assert_eq!(public_projects(&app).await, Vec::<String>::new(), "new editor projects start hidden");
    let own = app.api(Method::GET, "/api/v1/users/ada/projects", None, Some(&key)).await.json();
    assert_eq!(own["projects"], json!(["acme/late", "early"]), "the owner still sees them");

    // Each one can be shown again, and the next heartbeat keeps that choice.
    let csrf = b.csrf().await;
    let shown = b.post("/settings/projects", &[("csrf", &csrf), ("project", "acme/late"), ("hidden", "0")]).await;
    assert_eq!(shown.status, StatusCode::SEE_OTHER, "{}", shown.body);
    editor_beat(&app, &key, "acme/late", 400.0).await;
    assert_eq!(public_projects(&app).await, ["acme/late"]);
    let seen = app.st.pool.get().await.unwrap()
        .query_one("SELECT last_seen - first_seen FROM projects WHERE id = 'acme/late'", &[])
        .await
        .unwrap();
    // The two beats are stamped 100 seconds apart, plus however long the requests between them took.
    assert!(seen.get::<_, f64>(0) >= 100.0, "the row follows the editor's later sightings");
    app.finish().await;
}

#[tokio::test]
async fn upgrading_hides_editor_projects_already_stored_for_people_who_hide_new_ones() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    b.sign_in("Ada Lovelace", "ada@example.com").await;
    let key = editor_key(&mut b).await;
    set_hide_projects(&mut b, false).await;
    editor_beat(&app, &key, "early", 600.0).await;
    editor_beat(&app, &key, "acme/late", 500.0).await;
    // As an older server left it: the preference on, and no project rows for what only the editor saw.
    app.exec("UPDATE users SET hide_projects = TRUE; DELETE FROM projects").await;
    let upgrade = include_str!("../migrations/0022_hide_editor_projects.sql");
    app.st.pool.get().await.unwrap().batch_execute(upgrade).await.unwrap();

    assert_eq!(public_projects(&app).await, Vec::<String>::new());
    let c = app.st.pool.get().await.unwrap();
    let rows: Vec<(String, Option<String>, bool)> = c
        .query("SELECT id, repo_url, hidden FROM projects ORDER BY id", &[])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2)))
        .collect();
    assert_eq!(rows, [("acme/late".into(), Some("https://github.com/acme/late".into()), true), ("early".into(), None, true)]);
    app.finish().await;
}

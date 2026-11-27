mod common;
use axum::http::{Method, StatusCode};
use common::{upload, user_id, Browser, Chain, TestApp};
use parallax_server::{programs, util::now};
use serde_json::{json, Value};

async fn seed<'a>(app: &'a TestApp) -> (Browser<'a>, Browser<'a>, Browser<'a>, String, f64) {
    let mut owner = app.browser();
    owner.sign_in("Ada", "ada@example.com").await;
    let mut reviewer = app.browser();
    reviewer.sign_in("Rev", "rev@example.com").await;
    let mut other = app.browser();
    other.sign_in("Other", "other@example.com").await;
    app.exec("UPDATE users SET role='reviewer' WHERE username IN ('rev','other')").await;
    let token = owner.pair("laptop").await;
    let t = now();
    let mut c = Chain::default();
    c.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000013", t - 3600.0, t - 1800.0);
    c.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000010", t - 1200.0, t - 600.0);
    let r = upload(app, &token, c.take()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    programs::create(&app.st.pool, None, "pilot", "Pilot", "test").await.unwrap();
    let key = programs::new_key(&app.st.pool, None, "pilot", None, "test").await.unwrap().0;
    (owner, reviewer, other, key, t)
}
async fn preview(owner: &mut Browser<'_>, t: f64) -> Value {
    let csrf = owner.csrf().await;
    let r = owner
        .json(
            "/api/app/evidence/preview",
            json!({"csrf":csrf,"project":"project:v1:0000000000000000000000000000000000000000000000000000000000000013","start":t-4000.0,"end":t-100.0,"reviewer_username":"rev","program_slug":"pilot"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    r.json()["packet"].clone()
}
async fn submit(owner: &mut Browser<'_>, p: &Value) -> Value {
    let csrf = owner.csrf().await;
    let id = p["id"].as_str().unwrap();
    let r = owner.json(&format!("/api/app/evidence/{id}/submit"), json!({"csrf":csrf,"expected_hash":p["snapshot_hash"]})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    r.json()["packet"].clone()
}
#[tokio::test]
async fn consent_snapshot_is_private_immutable_scoped_and_revocable() {
    let app = TestApp::new().await;
    let (mut owner, mut rev, mut other, key, t) = seed(&app).await;
    let p = preview(&mut owner, t).await;
    let id = p["id"].as_str().unwrap();
    let path = format!("/api/app/evidence/{id}");
    assert_eq!(p["status"], "draft");
    assert!(p["submitted_at"].is_null());
    assert!(!p["snapshot"].to_string().contains("project:v1:0000000000000000000000000000000000000000000000000000000000000010"));
    assert!(p["snapshot"]["counted_s"].as_f64().unwrap() > 0.0);
    assert_eq!(rev.get(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(other.get(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(app.api(Method::GET, &format!("/api/v1/evidence/{id}"), None, Some(&key)).await.status, StatusCode::NOT_FOUND);
    let csrf = owner.csrf().await;
    assert_eq!(owner.json(&format!("{path}/submit"), json!({"csrf":"invalid","expected_hash":p["snapshot_hash"]})).await.status, StatusCode::FORBIDDEN);
    assert_eq!(owner.json(&format!("{path}/submit"), json!({"csrf":csrf,"expected_hash":"wrong"})).await.status, StatusCode::CONFLICT);
    let submitted = submit(&mut owner, &p).await;
    assert_eq!(submitted["snapshot"], p["snapshot"]);
    assert_eq!(submitted["status"], "submitted");
    assert_eq!(rev.get(&path).await.json()["packet"]["snapshot"], p["snapshot"]);
    assert_eq!(other.get(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(rev.get("/api/app/evidence?inbox=true").await.json()["packets"].as_array().unwrap().len(), 1);
    assert_eq!(other.get("/api/app/evidence?inbox=true").await.json()["packets"].as_array().unwrap().len(), 0);
    assert_eq!(app.api(Method::GET, &format!("/api/v1/evidence/{id}"), None, Some(&key)).await.status, StatusCode::OK);
    programs::create(&app.st.pool, None, "other-pilot", "Other", "test").await.unwrap();
    let other_key = programs::new_key(&app.st.pool, None, "other-pilot", None, "test").await.unwrap().0;
    assert_eq!(app.api(Method::GET, &format!("/api/v1/evidence/{id}"), None, Some(&other_key)).await.status, StatusCode::NOT_FOUND);
    let other_csrf = other.csrf().await;
    assert_eq!(other.json(&format!("{path}/revoke"), json!({"csrf":other_csrf})).await.status, StatusCode::NOT_FOUND);
    let r = owner.json(&format!("{path}/revoke"), json!({"csrf":csrf})).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(rev.get(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(app.api(Method::GET, &format!("/api/v1/evidence/{id}"), None, Some(&key)).await.status, StatusCode::NOT_FOUND);
    assert_eq!(owner.get(&path).await.json()["packet"]["status"], "revoked");
    let uid = user_id(&app, "ada").await;
    assert!(app.count("SELECT count(*) FROM audit_log WHERE target_user_id=$1 AND action='evidence.view'", uid).await > 0);
    app.finish().await;
}
#[tokio::test]
async fn acceptance_requires_scope_external_proof_and_revision_and_never_double_counts() {
    let app = TestApp::new().await;
    let (mut owner, mut rev, mut other, key, t) = seed(&app).await;
    let p = preview(&mut owner, t).await;
    submit(&mut owner, &p).await;
    let id = p["id"].as_str().unwrap();
    let path = format!("/api/app/evidence/{id}");
    let csrf = rev.csrf().await;
    for supported_seconds in [-1.0, 1e9] {
        let r = rev
            .json(
                &format!("{path}/decision"),
                json!({"csrf":csrf,"decision":"accepted","reason":"Synthetic test assessment","supported_seconds":supported_seconds}),
            )
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.body);
    }
    let d =
        rev.json(&format!("{path}/decision"), json!({"csrf":csrf,"decision":"accepted","reason":"Synthetic test assessment","supported_seconds":100.0})).await;
    assert_eq!(d.status, StatusCode::OK, "{}", d.body);
    assert_eq!(d.json()["packet"]["decision"]["supported_seconds"], 100.0);
    assert_eq!(d.json()["packet"]["snapshot"], p["snapshot"]);
    assert_eq!(
        rev.json(&format!("{path}/decision"), json!({"csrf":csrf,"decision":"needs_changes","reason":"Synthetic follow-up","supported_seconds":50.0}))
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(owner.get("/api/app/acceptance").await.json()["totals"]["confirmed_records"], 0, "review is not DB acceptance");
    let payload = json!({"csrf":csrf,"external_record_id":"synthetic-DB-row","status":"confirmed","weighted_projects":0.5,"accepted_seconds":100.0,"confirmation_source":"https://example.invalid/synthetic-confirmation","expected_revision":0});
    let other_csrf = other.csrf().await;
    let mut wrong = payload.clone();
    wrong["csrf"] = json!(other_csrf);
    assert_eq!(other.json(&format!("{path}/acceptance"), wrong).await.status, StatusCode::NOT_FOUND);
    let mut over = payload.clone();
    over["accepted_seconds"] = json!(1e9);
    assert_eq!(rev.json(&format!("{path}/acceptance"), over).await.status, StatusCode::BAD_REQUEST);
    let r = rev.json(&format!("{path}/acceptance"), payload.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let totals = owner.get("/api/app/acceptance").await.json()["totals"].clone();
    assert_eq!(totals["weighted_projects"], 0.5);
    assert_eq!(totals["accepted_seconds"], 100.0);
    assert_eq!(totals["confirmed_records"], 1);
    assert_eq!(rev.json(&format!("{path}/acceptance"), payload.clone()).await.status, StatusCode::CONFLICT);
    let second = preview(&mut owner, t).await;
    submit(&mut owner, &second).await;
    assert_eq!(rev.json(&format!("/api/app/evidence/{}/acceptance", second["id"].as_str().unwrap()), payload.clone()).await.status, StatusCode::CONFLICT);
    let mut correction = payload;
    correction["expected_revision"] = json!(1);
    correction["status"] = json!("rejected");
    let r = app.api(Method::POST, &format!("/api/v1/evidence/{id}/acceptance"), Some(correction), Some(&key)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(owner.get("/api/app/acceptance").await.json()["totals"]["confirmed_records"], 0);
    let exported = owner.get("/settings/export").await.json();
    assert_eq!(exported["acceptance_revisions"].as_array().unwrap().len(), 2);
    assert_eq!(exported["evidence_decisions"].as_array().unwrap().len(), 2);
    assert_eq!(exported["evidence_packets"].as_array().unwrap().len(), 2);
    assert_eq!(other.get("/api/app/acceptance?scope=service").await.status, StatusCode::FORBIDDEN);
    app.finish().await;
}
#[tokio::test]
async fn expiry_and_legacy_routes_do_not_bypass_consent() {
    let app = TestApp::new().await;
    let (mut owner, mut rev, _, key, t) = seed(&app).await;
    app.exec("UPDATE users SET is_public=false WHERE username='ada'").await;
    assert_eq!(app.api(Method::GET, "/api/v1/users/ada/stats", None, Some(&key)).await.status, StatusCode::FORBIDDEN);
    assert_eq!(app.api(Method::GET, "/api/v1/users/lookup_email/ada@example.com", None, Some(&key)).await.status, StatusCode::NOT_FOUND);
    assert_eq!(rev.get("/review/@ada").await.status, StatusCode::NOT_FOUND);
    let p = preview(&mut owner, t).await;
    submit(&mut owner, &p).await;
    assert_eq!(app.api(Method::GET, "/api/v1/users/lookup_email/ada@example.com", None, Some(&key)).await.status, StatusCode::OK);
    assert_eq!(app.api(Method::GET, "/api/v1/users/ada/heartbeats/spans", None, Some(&key)).await.status, StatusCode::FORBIDDEN);
    app.exec("UPDATE evidence_packets SET expires_at=now()-interval '1 second'").await;
    let id = p["id"].as_str().unwrap();
    assert_eq!(rev.get(&format!("/api/app/evidence/{id}")).await.status, StatusCode::NOT_FOUND);
    assert_eq!(app.api(Method::GET, "/api/v1/users/lookup_email/ada@example.com", None, Some(&key)).await.status, StatusCode::NOT_FOUND);
    app.finish().await;
}
#[tokio::test]
async fn retention_removes_old_history_preserves_chain_and_rebuilds_retained_time() {
    let app = TestApp::new().await;
    let mut owner = app.browser();
    owner.sign_in("Ada", "ada@example.com").await;
    let token = owner.pair("laptop").await;
    let uid = user_id(&app, "ada").await;
    let t = now();
    let mut c = Chain::default();
    c.editing("project:v1:000000000000000000000000000000000000000000000000000000000000000e", t - 60.0 * 86400.0, t - 60.0 * 86400.0 + 600.0);
    c.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000013", t - 3600.0, t - 1800.0);
    assert_eq!(upload(&app, &token, c.take()).await.status, StatusCode::OK);
    let csrf = owner.csrf().await;
    let r = owner.json("/api/app/privacy", json!({"csrf":csrf,"retention_days":30})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.json()["replay_context_days"], 2);
    assert_eq!(app.count("SELECT count(*) FROM spans WHERE user_id=$1 AND project='project:v1:000000000000000000000000000000000000000000000000000000000000000e'", uid).await, 0);
    let before = owner.get("/api/app/dashboard").await.json()["all_time_counted_s"].clone();
    parallax_server::credit::rebuild_user(&app.st.pool, uid).await.unwrap();
    assert_eq!(owner.get("/api/app/dashboard").await.json()["all_time_counted_s"], before);
    c.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000013", t - 1200.0, t - 600.0);
    let r = upload(&app, &token, c.take()).await;
    assert_eq!(r.status, StatusCode::OK, "chain continues: {}", r.body);
    let rows = app
        .st
        .pool
        .get()
        .await
        .unwrap()
        .query("SELECT count(*) FROM events e JOIN devices d ON d.id=e.device_id WHERE d.user_id=$1 AND e.ts<$2", &[&uid, &(t - 33.0 * 86400.0)])
        .await
        .unwrap();
    assert_eq!(rows[0].get::<_, i64>(0), 0);
    app.finish().await;
}
#[tokio::test]
async fn content_and_raw_paths_are_rejected_before_any_persistence() {
    let app = TestApp::new().await;
    let mut owner = app.browser();
    owner.sign_in("Ada", "ada@example.com").await;
    let token = owner.pair("laptop").await;
    let uid = user_id(&app, "ada").await;
    let mut c = Chain::default();
    c.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000013", now() - 600.0, now() - 300.0);
    let valid = c.take();
    for content in ["prompt_text", "source", "screenshot", "keys"] {
        let mut bad = valid.clone();
        bad[0][content] = json!("private");
        let r = upload(&app, &token, bad).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST);
        assert_eq!(r.json()["error"], "invalid_metadata");
    }
    let mut event = parallax_core::event::Event::new(
        now() - 10.0,
        Some("project:v1:0000000000000000000000000000000000000000000000000000000000000013".into()),
        parallax_core::event::Kind::FileSave { count: 1, paths: vec!["src/private.rs".into()] },
    );
    event.seal(parallax_core::event::GENESIS);
    assert_eq!(upload(&app, &token, vec![serde_json::to_value(event).unwrap()]).await.status, StatusCode::BAD_REQUEST);
    let mut named = parallax_core::event::Event::new(now() - 9.0, Some("RAW_PRIVATE_PROJECT/name".into()), parallax_core::event::Kind::Focus { class: parallax_core::event::Class::Editor });
    named.seal(parallax_core::event::GENESIS);
    let rejected = upload(&app, &token, vec![serde_json::to_value(named).unwrap()]).await;
    assert_eq!(rejected.status, StatusCode::BAD_REQUEST);
    assert_eq!(rejected.json()["error"], "invalid_metadata");
    assert_eq!(app.count("SELECT count(*) FROM events e JOIN devices d ON d.id=e.device_id WHERE d.user_id=$1", uid).await, 0);
    assert_eq!(upload(&app, &token, valid).await.status, StatusCode::OK);
    app.finish().await;
}
#[tokio::test]
async fn public_profiles_require_project_opt_in_and_exclude_routine_chronology() {
    let app = TestApp::new().await;
    let (mut owner, _, _, key, _) = seed(&app).await;
    let mut anon = app.browser();
    let page = anon.get("/@ada").await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(!page.body.contains("project:v1:0000000000000000000000000000000000000000000000000000000000000013"));
    assert!(!page.body.contains("project:v1:0000000000000000000000000000000000000000000000000000000000000010"));
    assert_eq!(app.api(Method::GET, "/api/v1/users/ada/stats?total_seconds=true", None, Some(&key)).await.json()["total_seconds"], 0);
    app.exec("UPDATE projects SET hidden=false WHERE id='project:v1:0000000000000000000000000000000000000000000000000000000000000013'").await;
    let page = anon.get("/@ada").await;
    assert!(page.body.contains("project:v1:0000000000000000000000000000000000000000000000000000000000000013"));
    assert!(!page.body.contains("project:v1:0000000000000000000000000000000000000000000000000000000000000010"));
    assert!(!page.body.contains("This week"));
    let details = app.api(Method::GET, "/api/v1/users/ada/projects/details", None, Some(&key)).await.json();
    assert!(!details.to_string().contains("first_heartbeat"));
    assert!(!details.to_string().contains("total_heartbeats"));
    assert!(owner.get("/api/app/dashboard").await.json()["projects"].to_string().contains("project:v1:0000000000000000000000000000000000000000000000000000000000000010"));
    app.finish().await;
}
#[tokio::test]
async fn administrators_need_assignment_and_account_deletion_cascades_private_packets() {
    let app = TestApp::new().await;
    let (mut owner, mut rev, _, _, t) = seed(&app).await;
    let mut admin = app.browser();
    admin.sign_in("Admin", "admin@example.com").await;
    app.exec("UPDATE users SET role='admin' WHERE email='admin@example.com'").await;
    let p = preview(&mut owner, t).await;
    submit(&mut owner, &p).await;
    let id = p["id"].as_str().unwrap();
    assert_eq!(admin.get(&format!("/api/app/evidence/{id}")).await.status, StatusCode::NOT_FOUND, "admin is not an implicit packet recipient");
    assert_eq!(admin.get("/api/app/evidence?inbox=true").await.json()["packets"], json!([]));
    assert_eq!(admin.get("/api/app/acceptance?scope=service").await.status, StatusCode::OK);
    let csrf = rev.csrf().await;
    assert_eq!(
        rev.json(&format!("/api/app/evidence/{id}/decision"), json!({"csrf":csrf,"decision":"accepted","reason":"Synthetic test","supported_seconds":100.0}))
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(rev.json(&format!("/api/app/evidence/{id}/acceptance"),json!({"csrf":csrf,"external_record_id":"delete-test","status":"confirmed","weighted_projects":1.0,"accepted_seconds":100.0,"confirmation_source":"https://example.invalid/delete-test","expected_revision":0})).await.status,StatusCode::OK);
    let uid = user_id(&app, "ada").await;
    parallax_server::accounts::delete(&app.st.pool, uid).await.unwrap();
    for table in ["evidence_packets", "evidence_decisions", "acceptance_records", "acceptance_revisions"] {
        let count: i64 = app.st.pool.get().await.unwrap().query_one(&format!("SELECT count(*) FROM {table}"), &[]).await.unwrap().get(0);
        assert_eq!(count, 0, "{table}");
    }
    assert_eq!(rev.get(&format!("/api/app/evidence/{id}")).await.status, StatusCode::NOT_FOUND);
    let rows = app
        .st
        .pool
        .get()
        .await
        .unwrap()
        .query("SELECT detail FROM audit_log WHERE action LIKE 'evidence.%' AND action<>'evidence.service_ledger'", &[])
        .await
        .unwrap();
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|r| r.get::<_, Value>(0) == json!({"retained_security_event":true})));
    app.finish().await;
}

#[tokio::test]
async fn private_apis_require_signin_and_cleanup_expires_and_scrubs_packets() {
    let app = TestApp::new().await;
    let mut anon = app.browser();
    for path in ["/api/app/evidence", "/api/app/evidence/ep_missing", "/api/app/acceptance", "/api/app/privacy"] {
        let r = anon.get(path).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{path}: {}", r.body);
        assert!(r.json()["error"].is_string());
    }
    let (mut owner, mut rev, _, _, t) = seed(&app).await;
    let p = preview(&mut owner, t).await;
    submit(&mut owner, &p).await;
    app.exec("UPDATE evidence_packets SET expires_at=now()-interval '61 days'").await;
    parallax_server::retention::cleanup(&app.st).await.unwrap();
    let id = p["id"].as_str().unwrap();
    let r = owner.get(&format!("/api/app/evidence/{id}")).await.json();
    assert_eq!(r["packet"]["status"], "expired");
    assert_eq!(r["packet"]["snapshot"], json!({}));
    assert_eq!(rev.get(&format!("/api/app/evidence/{id}")).await.status, StatusCode::NOT_FOUND);
    app.finish().await;
}

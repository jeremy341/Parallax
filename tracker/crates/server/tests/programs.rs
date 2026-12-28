mod common;

use axum::http::{Method, StatusCode};
use common::review::*;
use common::{Resp, TestApp};
use parallax_server::programs;
use serde_json::{json, Value};

async fn actions(app: &TestApp) -> Vec<String> {
    let c = app.st.pool.get().await.unwrap();
    c.query("SELECT action FROM audit_log WHERE action LIKE 'program.%' ORDER BY id", &[]).await.unwrap().iter().map(|r| r.get(0)).collect()
}

#[tokio::test]
async fn programs_and_keys_are_managed_and_audited() {
    let app = TestApp::new().await;
    let pool = &app.st.pool;
    assert!(programs::create(pool, None, "A", "Bad slug", "test").await.is_err());
    assert!(programs::create(pool, None, "ok-slug", "  ", "test").await.is_err());
    programs::create(pool, None, "stardance", "Stardance", "test").await.unwrap();
    assert!(programs::create(pool, None, "stardance", "Again", "test").await.unwrap_err().to_string().contains("already exists"));
    assert!(programs::new_key(pool, None, "nope", None, "test").await.unwrap_err().to_string().contains("no program"));

    let (a, pa) = programs::new_key(pool, None, "stardance", Some("site"), "test").await.unwrap();
    let (b, pb) = programs::new_key(pool, None, "stardance", None, "test").await.unwrap();
    assert!(a.starts_with("kp_") && a.len() > 40 && a != b);
    assert_eq!((pa.as_str(), pb.as_str()), (&a[..11], &b[..11]));

    let c = pool.get().await.unwrap();
    let leaked: i64 = c.query_one("SELECT count(*) FROM api_keys WHERE token_hash = $1 OR prefix = $1", &[&a]).await.unwrap().get(0);
    assert_eq!(leaked, 0, "the key is never stored");
    let logged: i64 = c.query_one("SELECT count(*) FROM audit_log WHERE detail::text LIKE '%' || $1 || '%'", &[&a]).await.unwrap().get(0);
    assert_eq!(logged, 0, "nor logged");

    assert!(programs::key_by_token(&app.st, &a).await.unwrap().is_some());
    assert!(programs::key_by_token(&app.st, "kp_nope").await.unwrap().is_none());
    assert!(programs::key_by_token(&app.st, "not-a-program-key").await.unwrap().is_none());

    for bad in ["", "kp_", "kp_abc", "abcdefghijk"] {
        assert!(programs::revoke(pool, None, None, bad, "test").await.is_err(), "{bad:?}");
    }
    assert!(programs::revoke(pool, None, None, "kp_zzzzzzzz", "test").await.unwrap_err().to_string().contains("no live"));
    let (slug, full) = programs::revoke(pool, None, None, &pa[..7], "test").await.unwrap();
    assert_eq!((slug.as_str(), full.as_str()), ("stardance", pa.as_str()));
    assert!(programs::key_by_token(&app.st, &a).await.unwrap().is_none());
    assert!(programs::key_by_token(&app.st, &b).await.unwrap().is_some(), "other keys keep working");
    assert!(programs::revoke(pool, None, None, &pa, "test").await.is_err(), "already revoked");

    let (full_key, full_prefix) = programs::new_key(pool, None, "stardance", None, "test").await.unwrap();
    let (slug, revoked_prefix) = programs::revoke(pool, None, None, &full_key, "test").await.unwrap();
    assert_eq!((slug.as_str(), revoked_prefix.as_str()), ("stardance", full_prefix.as_str()));
    assert!(programs::key_by_token(&app.st, &full_key).await.unwrap().is_none(), "a copied full key revokes the exact token");

    let list = programs::list(pool).await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!((list[0].slug.as_str(), list[0].name.as_str()), ("stardance", "Stardance"));
    assert_eq!(list[0].keys.len(), 3);
    assert_eq!((list[0].keys[0].name.as_deref(), list[0].keys[0].revoked_at.is_some()), (Some("site"), true));
    assert_eq!((list[0].keys[1].name.clone(), list[0].keys[1].revoked_at.is_some(), list[0].keys[1].last_used_at.is_some()), (None, false, true));
    assert_eq!(list[0].keys[2].revoked_at.is_some(), true);

    assert_eq!(actions(&app).await, ["program.create", "program.key_create", "program.key_create", "program.key_revoke", "program.key_create", "program.key_revoke"]);
    app.finish().await;
}

/// Every route of one program, with a body good enough to get past everything but the question of who is asking.
fn routes(slug: &str, id: i64) -> Vec<(&'static str, String, Value)> {
    let p = format!("/api/programs/{slug}");
    let s = format!("{p}/submissions/{id}");
    let mut all: Vec<(&str, String, Value)> = ["queue", "settings", "team", "developers"]
        .iter()
        .map(|path| ("GET", format!("{p}/{path}"), Value::Null))
        .collect();
    all.push(("GET", s.clone(), Value::Null));
    all.push(("GET", format!("{s}/pictures/1/1"), Value::Null));
    for (path, body) in [
        ("claim", json!({})), ("release", json!({})), ("notes", json!({ "body": "x" })), ("recheck", json!({})),
        ("decision", json!({ "outcome": "approved", "version": 1 })), ("second", json!({ "agree": true, "version": 1 })),
        ("reopen", json!({ "reason": "x" })), ("proof/1", json!({ "decision": "ok" })),
    ] {
        all.push(("POST", format!("{s}/{path}"), body));
    }
    for (path, body) in [
        ("next", json!({})),
        ("settings", json!({ "name": "X", "about": "", "second_look": false, "second_look_hours": 40, "second_look_one_in": 0,
                             "appeal_days": 30, "checks_off": [], "replies": [] })),
        ("team/invite", json!({ "role": "lead" })),
        ("team/uninvite", json!({ "id": 1 })),
        ("team/role", json!({ "username": "yara", "role": "lead" })),
        ("team/remove", json!({ "username": "yara" })),
        ("developers/addresses", json!({ "addresses": [] })),
        ("developers/secret", json!({})),
        ("developers/keys", json!({ "name": "x" })),
        ("developers/keys/revoke", json!({ "prefix": "kp_abcdefgh" })),
        ("developers/webhooks", json!({ "url": "https://hooks.example.com/x" })),
        ("developers/webhooks/delete", json!({ "id": 1 })),
        ("developers/webhooks/test", json!({ "id": 1 })),
        ("developers/deliveries/resend", json!({ "id": 1 })),
    ] {
        all.push(("POST", format!("{p}/{path}"), body));
    }
    all
}

async fn call(p: &mut Person<'_>, method: &str, path: &str, body: &Value) -> Resp {
    if method == "GET" {
        p.get(path).await
    } else {
        p.send(path, body.clone()).await
    }
}

#[tokio::test]
async fn one_program_never_learns_anything_of_another() {
    let folder = std::env::temp_dir().join(format!("parallax-programs-test-{}", std::process::id()));
    let app = TestApp::with(&[("PARALLAX_PROOF_DIR", folder.to_str().unwrap())]).await;
    let _ = app.st.second_roll.set(|| 1);
    let ada = person(&app, "Ada").await;
    let mut ann = person(&app, "Ann").await;
    let mut rae = person(&app, "Rae").await;
    let mut yara = person(&app, "Yara").await;
    let mut boss = person(&app, "Boss").await;
    let mut staff = person(&app, "Sue").await;
    site_role(&app, &boss, "admin").await;
    site_role(&app, &staff, "reviewer").await;
    let a = program(&app, "alpha").await;
    let b = program(&app, "bravo").await;
    member(&app, &a, &ann, "lead").await;
    member(&app, &a, &rae, "reviewer").await;
    member(&app, &b, &yara, "lead").await;
    connect(&app, &a, &ada, ALL).await;
    connect(&app, &b, &ada, ALL).await;
    let start = ago(3.0) + 8.0 * H;
    counted(&app, &ada, "ada/site", start, start + 2.0 * H).await;

    // The same person, repository, time and picture in both.
    let ours = submit(&app, &a, &ada, "one", "ada/site", H).await;
    let mut body = sent("ada", "hidden-external", "ada/site", H);
    body["title"] = json!("Zebra title");
    let theirs = ok(&api(&app, &b, INTAKE, Some(body)).await)["id"].as_i64().unwrap();
    let request: i64 = app
        .st
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            &format!(
                "INSERT INTO proof_requests (user_id, device_id, reason, day, start_ts, end_ts, due_ts, sent_at)
                 SELECT user_id, id, 'random', '{}', {start}, {}, 1, now() FROM devices WHERE user_id = {} RETURNING id",
                date(start), start + 600.0, ada.id
            ),
            &[],
        )
        .await
        .unwrap()
        .get(0);
    let at = base(&b, theirs);
    yara.write(&format!("{at}/notes"), json!({ "body": "zebra note" })).await;
    yara.write(&format!("{at}/proof/{request}"), json!({ "decision": "not_ok", "note": "zebra answer" })).await;
    let rejected = json!({ "outcome": "rejected", "reasons": ["outside_rules"], "message": "zebra message" });
    ok(&decide(&mut yara, &b, theirs, rejected).await);
    let invite = yara.write("/api/programs/bravo/team/invite", json!({ "role": "reviewer" })).await;
    let invite_id = yara.read("/api/programs/bravo/team").await["invites"][0]["id"].as_i64().unwrap();
    assert!(invite["url"].as_str().unwrap().contains("inv_"));
    let prefix = b.key[..11].to_string();
    // A webhook of Bravo's with something delivered to it. Written directly: nothing is sent from a test.
    let c = app.st.pool.get().await.unwrap();
    let hook: i64 = c
        .query_one(
            "INSERT INTO webhook_endpoints (program_id, url, host, events, secret)
             SELECT id, 'https://zebra.example.com/hook', 'zebra.example.com', ARRAY['submission.decided'], 'whsec_zebra'
             FROM programs WHERE slug = 'bravo' RETURNING id",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    let delivery: i64 = c
        .query_one(
            "INSERT INTO webhook_deliveries (endpoint_id, event, payload, state) VALUES ($1, 'submission.decided', '{}', 'sent') RETURNING id",
            &[&hook],
        )
        .await
        .unwrap()
        .get(0);
    drop(c);
    for (path, id) in [("webhooks/delete", hook), ("webhooks/test", hook), ("deliveries/resend", delivery)] {
        let res = ann.send(&format!("/api/programs/alpha/developers/{path}"), json!({ "id": id })).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{path}: {}", res.body);
    }

    // To anyone who is not a member of it, a program does not exist.
    for p in [&mut ann, &mut rae, &mut boss, &mut staff] {
        for (method, path, body) in routes("bravo", theirs) {
            let res = call(p, method, &path, &body).await;
            assert_eq!(res.status, StatusCode::NOT_FOUND, "{} {method} {path}: {}", p.username, res.body);
        }
    }
    // Nor does another program's submission on one's own routes.
    for (method, path, body) in routes("alpha", theirs).into_iter().filter(|r| r.1.contains("/submissions/")) {
        let res = call(&mut ann, method, &path, &body).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{method} {path}: {}", res.body);
    }
    let res = ann.send("/api/programs/alpha/team/uninvite", json!({ "id": invite_id })).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.body);
    let res = ann.send("/api/programs/alpha/developers/keys/revoke", json!({ "prefix": prefix })).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.body);
    assert!(programs::key_by_token(&app.st, &b.key).await.unwrap().is_some());

    // A reviewer is not a lead.
    for (method, path, body) in routes("alpha", ours) {
        // `contains` takes the webhook routes in with "/developers".
        let lead_only = ["/settings", "/developers", "/team/invite", "/team/uninvite", "/team/role", "/team/remove", "/reopen"]
            .iter()
            .any(|part| path.contains(part));
        if lead_only {
            let res = call(&mut rae, method, &path, &body).await;
            assert_eq!(res.status, StatusCode::FORBIDDEN, "{method} {path}: {}", res.body);
        }
    }

    // A key reaches only its own program's submissions.
    let one = format!("{INTAKE}/{theirs}");
    for (path, body) in [(one.clone(), None), (format!("{one}/withdraw"), Some(json!({}))), (format!("{one}/appeal"), Some(json!({ "text": "x" })))] {
        let res = api(&app, &a, &path, body).await;
        assert_eq!((res.status, res.json()["code"].as_str()), (StatusCode::NOT_FOUND, Some("not_found")), "{path}: {}", res.body);
    }
    assert_eq!(ok(&api(&app, &a, &format!("{INTAKE}?external_id=hidden-external"), None).await)["submissions"], json!([]));

    // Nothing answered to Alpha speaks of Bravo, its submission or its people.
    let mut answers = vec![api(&app, &a, INTAKE, None).await.body, api(&app, &a, &format!("{INTAKE}/{ours}"), None).await.body];
    for (method, path, _) in routes("alpha", ours).into_iter().filter(|r| r.0 == "GET" && !r.1.contains("/pictures/")) {
        let res = call(&mut ann, method, &path, &Value::Null).await;
        assert_eq!(res.status, StatusCode::OK, "{path}: {}", res.body);
        answers.push(res.body);
    }
    for show in ["second_look", "appeal", "mine", "done"] {
        answers.push(ann.get(&format!("/api/programs/alpha/queue?show={show}&q=zebra")).await.body);
    }
    ann.write(&format!("{}/recheck", base(&a, ours)), json!({})).await;
    answers.push(ann.get(&base(&a, ours)).await.body);
    answers.push(ann.get("/api/programs").await.body);
    answers.push(api(&app, &a, INTAKE, Some(sent("ada", "two", "ada/site", H))).await.body);
    for answer in &answers {
        let low = answer.to_lowercase();
        for word in ["bravo", "zebra", "hidden-external", "yara"] {
            // The person's one repository and name may of course be there.
            assert!(!low.contains(word), "{word}: {answer}");
        }
    }
    let _ = std::fs::remove_dir_all(folder);
    app.finish().await;
}

#[tokio::test]
async fn teams_keep_a_lead_invites_work_once_and_nobody_reviews_themselves() {
    let app = TestApp::new().await;
    let mut ann = person(&app, "Ann").await;
    let mut rae = person(&app, "Rae").await;
    let mut joe = person(&app, "Joe").await;
    ann.write("/api/programs", json!({ "slug": "alpha", "name": "Alpha" })).await;
    let a = Program { slug: "alpha".into(), key: String::new() };

    let res = ann.send("/api/programs/alpha/team/remove", json!({ "username": "ann" })).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "the last lead cannot leave: {}", res.body);
    let res = ann.send("/api/programs/alpha/team/role", json!({ "username": "ann", "role": "reviewer" })).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "nor step down: {}", res.body);

    let code = |url: &Value| url.as_str().unwrap().split("/review/join/").nth(1).unwrap().to_string();
    let first = code(&ann.write("/api/programs/alpha/team/invite", json!({ "role": "reviewer" })).await["url"]);
    assert_eq!(rae.read(&format!("/api/programs/invites/{first}")).await["role"], "reviewer");
    rae.write(&format!("/api/programs/invites/{first}"), json!({})).await;
    let res = joe.send(&format!("/api/programs/invites/{first}"), json!({})).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "used: {}", res.body);
    assert_eq!(joe.get(&format!("/api/programs/invites/{first}")).await.status, StatusCode::NOT_FOUND);
    let late = code(&ann.write("/api/programs/alpha/team/invite", json!({ "role": "lead" })).await["url"]);
    app.exec("UPDATE program_invites SET expires_at = now() - interval '1 second' WHERE used_at IS NULL").await;
    assert_eq!(joe.send(&format!("/api/programs/invites/{late}"), json!({})).await.status, StatusCode::NOT_FOUND, "run out");
    assert_eq!(app.count("SELECT count(*) FROM program_members WHERE user_id = $1", joe.id).await, 0);
    assert_eq!(app.count("SELECT count(*) FROM program_invites WHERE code_hash LIKE 'inv\\_%' AND id <> $1", 0).await, 0, "codes are stored hashed");

    // A member's own project can be sent to the program, and is not theirs to see there.
    app.exec("UPDATE programs SET redirect_uris = ARRAY['https://hours.example.com/callback']").await;
    let key = programs::new_key(&app.st.pool, None, "alpha", None, "test").await.unwrap().0;
    let a = Program { key, ..a };
    connect(&app, &a, &rae, ALL).await;
    counted(&app, &rae, "rae/site", ago(3.0), ago(3.0) + 2.0 * H).await;
    let own = submit(&app, &a, &rae, "own", "rae/site", H).await;
    assert_eq!(rae.get(&base(&a, own)).await.status, StatusCode::NOT_FOUND);
    let res = rae.send(&format!("{}/decision", base(&a, own)), json!({ "outcome": "approved", "version": 1 })).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.body);
    assert_eq!(rae.read("/api/programs/alpha/queue").await["rows"], json!([]));
    assert_eq!(rae.write("/api/programs/alpha/next", json!({})).await["id"], Value::Null);
    assert_eq!(ann.read(&base(&a, own)).await["username"], "rae");

    // Gone from the team, gone from its pages; and a banned account is no member.
    ann.write("/api/programs/alpha/team/remove", json!({ "username": "rae" })).await;
    assert_eq!(rae.get("/api/programs/alpha/queue").await.status, StatusCode::NOT_FOUND);
    app.exec("UPDATE users SET trust = 'banned' WHERE username = 'ann'").await;
    assert!(!ann.get("/api/programs/alpha/queue").await.status.is_success());
    assert_eq!(app.api(Method::GET, "/api/programs/alpha/queue", None, None).await.status, StatusCode::UNAUTHORIZED);
    app.finish().await;
}

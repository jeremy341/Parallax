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

/// The submit link is gone: a program takes what people send on its own site.
#[tokio::test]
async fn there_is_no_submit_link() {
    let app = TestApp::new().await;
    let mut lea = person(&app, "Lea").await;
    let games = program(&app, "games").await;
    member(&app, &games, &lea, "lead").await;
    assert_eq!(lea.get("/submit/games").await.status, StatusCode::NOT_FOUND);
    let res = lea.send("/api/programs/games/developers/form", json!({ "url": "" })).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.body);
    let settings = lea.read("/api/programs/games/developers").await;
    assert!(settings.get("form_url").is_none() && settings.get("submit_url").is_none(), "{settings}");
    app.finish().await;
}

/// Every route of one program's page, with a body good enough to get past everything but who is asking.
fn routes(slug: &str) -> Vec<(&'static str, String, Value)> {
    let p = format!("/api/programs/{slug}/developers");
    let mut all = vec![("GET", p.clone(), Value::Null)];
    for (path, body) in [
        ("addresses", json!({ "addresses": [] })),
        ("secret", json!({})),
        ("keys", json!({ "name": "x" })),
        ("keys/revoke", json!({ "prefix": "kp_abcdefgh" })),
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
async fn only_a_lead_manages_a_programs_keys_and_only_their_own_programs() {
    let app = TestApp::new().await;
    let mut ann = person(&app, "Ann").await;
    let mut rae = person(&app, "Rae").await;
    let mut yara = person(&app, "Yara").await;
    let mut boss = person(&app, "Boss").await;
    site_role(&app, &boss, "admin").await;
    let a = program(&app, "alpha").await;
    let b = program(&app, "bravo").await;
    member(&app, &a, &ann, "lead").await;
    // Left over from the review desk: a reviewer's row opens nothing now.
    member(&app, &b, &rae, "reviewer").await;
    member(&app, &b, &yara, "lead").await;

    for p in [&mut ann, &mut rae, &mut boss] {
        for (method, path, body) in routes("bravo") {
            let res = call(p, method, &path, &body).await;
            assert_eq!(res.status, StatusCode::NOT_FOUND, "{} {method} {path}: {}", p.username, res.body);
        }
        assert!(!p.read("/api/programs").await.to_string().contains("bravo"), "{}", p.username);
    }
    let res = ann.send("/api/programs/alpha/developers/keys/revoke", json!({ "prefix": &b.key[..11] })).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.body);
    assert!(programs::key_by_token(&app.st, &b.key).await.unwrap().is_some());

    let made = yara.write("/api/programs/bravo/developers/keys", json!({ "name": "site" })).await;
    let shown = yara.read("/api/programs/bravo/developers").await;
    assert!(made["key"].as_str().unwrap().starts_with("kp_") && !shown.to_string().contains(made["key"].as_str().unwrap()));
    yara.write("/api/programs/bravo/developers/keys/revoke", json!({ "prefix": made["prefix"] })).await;
    assert!(programs::key_by_token(&app.st, made["key"].as_str().unwrap()).await.unwrap().is_none());

    // The desk's routes are gone.
    for path in ["/api/programs/bravo/queue", "/api/programs/bravo/team", "/api/programs/bravo/settings"] {
        assert_eq!(yara.get(path).await.status, StatusCode::NOT_FOUND, "{path}");
    }
    app.finish().await;
}

#[tokio::test]
async fn making_a_program_makes_its_maker_the_lead_and_a_banned_account_is_none() {
    let app = TestApp::new().await;
    let mut ann = person(&app, "Ann").await;
    ann.write("/api/programs", json!({ "slug": "alpha", "name": "Alpha" })).await;
    let home = ann.read("/api/programs").await;
    assert_eq!((home["programs"][0]["slug"].as_str(), home["can_create"].as_bool()), (Some("alpha"), Some(true)));
    ann.read("/api/programs/alpha/developers").await;
    assert_eq!(app.api(Method::GET, "/api/programs", None, None).await.status, StatusCode::UNAUTHORIZED);
    app.exec("UPDATE users SET trust = 'banned' WHERE username = 'ann'").await;
    assert!(!ann.get("/api/programs/alpha/developers").await.status.is_success());
    app.finish().await;
}

/// A server still set up for the review desk starts, and `/review` says where things went.
#[tokio::test]
async fn old_review_addresses_say_where_things_went() {
    let app = TestApp::with(&[("PARALLAX_REVIEW_APP", "http://127.0.0.1:3100")]).await;
    let mut ada = app.browser();
    for path in ["/review", "/review/", "/review/alpha/s/3"] {
        let res = ada.get(path).await;
        assert_eq!(res.status, StatusCode::OK, "{path}");
        assert!(res.body.contains("Parallax Review is gone") && res.body.contains("/app/programs/"), "{path}: {}", res.body);
    }
    app.finish().await;
}

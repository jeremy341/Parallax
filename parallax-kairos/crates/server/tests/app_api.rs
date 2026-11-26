mod common;

use axum::http::{header, StatusCode};
use chrono::Utc;
use common::{upload, Browser, Chain, Resp, TestApp};
use parallax_core::event::Kind;
use parallax_server::util::now;
use serde_json::Value;

const DAY: f64 = 86_400.0;
const SHA_A: &str = "abc1234def5678abc1234def5678abc1234def56";
const SHA_B: &str = "bbbb2220000000000000000000000000000000aa";
const ROUTES: [&str; 4] = ["/api/app/me", "/api/app/dashboard", "/api/app/project?name=ada%2Fsite", "/api/app/project"];

fn commit(sha: &str, files: u32, added: u32, removed: u32) -> Kind {
    Kind::Commit { sha: sha.into(), files, added, removed, authored: None, committed: None, via: None, changes: vec![], replaces: None }
}

fn assert_json_no_store(r: &Resp) {
    let ct = r.headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("");
    assert!(ct.starts_with("application/json"), "content type {ct:?}: {}", r.body);
    assert_eq!(r.headers[header::CACHE_CONTROL].to_str().unwrap(), "no-store");
}

/// Ada, in UTC, with a prompt and its reply (agent time), one editing stretch and two commits, all yesterday.
async fn seed_ada(app: &TestApp, ada: &mut Browser<'_>) {
    ada.sign_in("Ada Lovelace", "ada@example.com").await;
    app.exec("UPDATE users SET timezone = 'UTC' WHERE username = 'ada'").await;
    let token = ada.pair("ada-laptop").await;
    let base = (now() / DAY).floor() * DAY - DAY;
    let mut c = Chain::default();
    c.prompt(base + 36_000.0, Some("ada/site"), "claude-code");
    c.reply(base + 36_100.0, Some("ada/site"), "claude-code");
    c.editing("ada/site", base + 39_600.0, base + 43_200.0);
    c.push(base + 43_300.0, Some("ada/site"), commit(SHA_A, 3, 12, 4));
    c.push(base + 43_400.0, Some("ada/site"), commit(SHA_B, 1, 1, 0));
    assert_eq!(upload(app, &token, c.take()).await.status, StatusCode::OK);
}

fn sum(list: &Value, key: &str) -> f64 {
    list.as_array().unwrap().iter().map(|d| d[key].as_f64().unwrap()).sum()
}

#[tokio::test]
async fn signed_out_gets_json_401_from_every_route() {
    let app = TestApp::new().await;
    let mut anon = app.browser();
    for path in ROUTES {
        let r = anon.get(path).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{path}: {}", r.body);
        assert_json_no_store(&r);
        assert_eq!(r.json()["error"], "sign in first", "{path}");
    }
    app.finish().await;
}

#[tokio::test]
async fn a_signed_in_user_gets_the_contract_shape() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    seed_ada(&app, &mut ada).await;

    let me = ada.get("/api/app/me").await;
    assert_eq!(me.status, StatusCode::OK, "{}", me.body);
    assert_json_no_store(&me);
    let me = me.json();
    assert_eq!(me["user"]["username"], "ada");
    assert_eq!(me["user"]["timezone"], "UTC");
    assert_eq!(me["user"]["role"], "user");
    assert!(me["user"]["avatar"].as_str().unwrap().starts_with("<svg"));
    assert!(!me["csrf"].as_str().unwrap().is_empty());

    let dash = ada.get("/api/app/dashboard").await;
    assert_eq!(dash.status, StatusCode::OK, "{}", dash.body);
    assert_json_no_store(&dash);
    let d = dash.json();
    let days = d["days"].as_array().unwrap();
    assert_eq!(days.len(), 30);
    let today = Utc::now().date_naive();
    assert_eq!(days[29]["date"], today.to_string());
    assert_eq!(days[0]["date"], today.checked_sub_days(chrono::Days::new(29)).unwrap().to_string());
    // Agent time is never added to counted time.
    let counted = sum(&d["days"], "counted_s");
    let agent = sum(&d["days"], "agent_s");
    assert!(counted > 0.0 && agent > 0.0, "{}", d);
    assert!((d["all_time_counted_s"].as_f64().unwrap() - counted).abs() < 1e-6, "{}", d);
    let last_week: Vec<Value> = days[23..].to_vec();
    assert!((d["week"]["counted_s"].as_f64().unwrap() - sum(&Value::Array(last_week.clone()), "counted_s")).abs() < 1e-6);
    assert!((d["week"]["agent_s"].as_f64().unwrap() - sum(&Value::Array(last_week), "agent_s")).abs() < 1e-6);
    assert_eq!(d["projects"][0]["name"], "ada/site");
    assert!(d["classes"].as_array().unwrap().iter().all(|c| ["typing", "reading", "editing", "testing", "terminal", "bridge", "trip", "other"].contains(&c["id"].as_str().unwrap())));
    assert!(d["languages"].is_array());
    assert!(d["today_spans"].is_array());
    assert_eq!(d["devices"].as_array().unwrap().len(), 1);
    assert_eq!(d["devices"][0]["online"], true);

    let project = ada.get("/api/app/project?name=ada%2Fsite").await;
    assert_eq!(project.status, StatusCode::OK, "{}", project.body);
    assert_json_no_store(&project);
    let p = project.json();
    assert_eq!(p["name"], "ada/site");
    assert_eq!(p["days"].as_array().unwrap().len(), 30);
    assert_eq!(p["days"][29]["date"], today.to_string());
    assert_eq!(p["commit_count"], 2);
    let commits = p["commits"].as_array().unwrap();
    assert_eq!(commits.len(), 2);
    assert_eq!(commits[0]["short"], SHA_B[..7]);
    assert!(commits[0]["at"].as_f64().unwrap() >= commits[1]["at"].as_f64().unwrap());
    assert!(commits[0]["url"].as_str().unwrap().starts_with("https://github.com/ada/site/commit/"));
    assert!(p["total_counted_s"].as_f64().unwrap() > 0.0);
    assert!(p["week_agent_s"].as_f64().unwrap() > 0.0);
    assert!(p["languages"].is_array() && p["classes"].is_array());

    // A name with no slash needs no encoding either.
    let plain = ada.get("/api/app/project?name=ada/site").await;
    assert_eq!(plain.status, StatusCode::OK, "{}", plain.body);
    app.finish().await;
}

#[tokio::test]
async fn one_user_cannot_see_another_users_project() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    seed_ada(&app, &mut ada).await;

    let mut bob = app.browser();
    bob.sign_in("Bob Builder", "bob@example.com").await;
    for path in ["/api/app/project?name=ada%2Fsite", "/api/app/project?name=nope", "/api/app/project?name=", "/api/app/project"] {
        let r = bob.get(path).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{path}: {}", r.body);
        assert_json_no_store(&r);
        assert_eq!(r.json()["error"], "no such project", "{path}");
    }

    // The user is only ever the signed-in one; a username in the query changes nothing.
    let me = bob.get("/api/app/me?username=ada").await.json();
    assert_eq!(me["user"]["username"], "bob");
    let d = bob.get("/api/app/dashboard?user=ada").await.json();
    assert_eq!(d["projects"].as_array().unwrap().len(), 0);
    assert_eq!(d["all_time_counted_s"], 0.0);

    assert_eq!(ada.get("/api/app/project?name=ada%2Fsite").await.status, StatusCode::OK);
    app.finish().await;
}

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
const ROUTES: [&str; 4] = [
    "/api/app/me",
    "/api/app/dashboard",
    "/api/app/project?name=project%3Av1%3A0000000000000000000000000000000000000000000000000000000000000012",
    "/api/app/project",
];

fn commit(sha: &str, files: u32, added: u32, removed: u32) -> Kind {
    Kind::Commit {
        sha: sha.into(),
        files,
        added,
        removed,
        authored: None,
        committed: None,
        via: None,
        changes: vec![],
        replaces: None,
    }
}

fn assert_json_no_store(r: &Resp) {
    let ct = r
        .headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(
        ct.starts_with("application/json"),
        "content type {ct:?}: {}",
        r.body
    );
    assert_eq!(
        r.headers[header::CACHE_CONTROL].to_str().unwrap(),
        "no-store"
    );
}

/// Ada, in UTC, with a prompt and its reply (agent time), one editing stretch and two commits, all yesterday.
async fn seed_ada(app: &TestApp, ada: &mut Browser<'_>) {
    ada.sign_in("Ada Lovelace", "ada@example.com").await;
    app.exec("UPDATE users SET timezone = 'UTC' WHERE username = 'ada'")
        .await;
    let token = ada.pair("ada-laptop").await;
    let base = (now() / DAY).floor() * DAY - DAY;
    let mut c = Chain::default();
    c.prompt(base + 36_000.0, Some("project:v1:0000000000000000000000000000000000000000000000000000000000000012"), "claude-code");
    c.push_from(
        base + 36_000.0,
        Some("project:v1:0000000000000000000000000000000000000000000000000000000000000012"),
        "claude-code",
        Kind::AgentStart {
            session: "s1".into(),
        },
    );
    c.reply(base + 36_100.0, Some("project:v1:0000000000000000000000000000000000000000000000000000000000000012"), "claude-code");
    c.editing("project:v1:0000000000000000000000000000000000000000000000000000000000000012", base + 39_600.0, base + 43_200.0);
    c.push(base + 43_300.0, Some("project:v1:0000000000000000000000000000000000000000000000000000000000000012"), commit(SHA_A, 3, 12, 4));
    c.push(base + 43_400.0, Some("project:v1:0000000000000000000000000000000000000000000000000000000000000012"), commit(SHA_B, 1, 1, 0));
    assert_eq!(upload(app, &token, c.take()).await.status, StatusCode::OK);
    // Explicit owner-supplied repository metadata; opaque capture never infers a URL.
    app.exec("UPDATE projects SET repo_url='https://github.com/ada/site' WHERE id='project:v1:0000000000000000000000000000000000000000000000000000000000000012'").await;
}

fn sum(list: &Value, key: &str) -> f64 {
    list.as_array()
        .unwrap()
        .iter()
        .map(|d| d[key].as_f64().unwrap())
        .sum()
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
    assert_eq!(
        days[0]["date"],
        today
            .checked_sub_days(chrono::Days::new(29))
            .unwrap()
            .to_string()
    );
    // Agent time is never added to counted time.
    let counted = sum(&d["days"], "counted_s");
    let agent = sum(&d["days"], "agent_s");
    assert!(counted > 0.0 && agent > 0.0, "{}", d);
    assert!(
        (d["all_time_counted_s"].as_f64().unwrap() - counted).abs() < 1e-6,
        "{}",
        d
    );
    let last_week: Vec<Value> = days[23..].to_vec();
    assert!(
        (d["week"]["counted_s"].as_f64().unwrap()
            - sum(&Value::Array(last_week.clone()), "counted_s"))
        .abs()
            < 1e-6
    );
    assert!(
        (d["week"]["agent_s"].as_f64().unwrap() - sum(&Value::Array(last_week), "agent_s")).abs()
            < 1e-6
    );
    assert_eq!(d["projects"][0]["name"], "project:v1:0000000000000000000000000000000000000000000000000000000000000012");
    assert!(d["classes"].as_array().unwrap().iter().all(|c| [
        "typing", "reading", "editing", "testing", "terminal", "bridge", "trip", "other"
    ]
    .contains(&c["id"].as_str().unwrap())));
    assert!(d["languages"].is_array());
    assert!(d["today_spans"].is_array());
    assert_eq!(d["devices"].as_array().unwrap().len(), 1);
    assert_eq!(d["devices"][0]["online"], true);

    let project = ada.get("/api/app/project?name=project%3Av1%3A0000000000000000000000000000000000000000000000000000000000000012").await;
    assert_eq!(project.status, StatusCode::OK, "{}", project.body);
    assert_json_no_store(&project);
    let p = project.json();
    assert_eq!(p["name"], "project:v1:0000000000000000000000000000000000000000000000000000000000000012");
    assert_eq!(p["days"].as_array().unwrap().len(), 30);
    assert_eq!(p["days"][29]["date"], today.to_string());
    assert_eq!(p["commit_count"], 2);
    let commits = p["commits"].as_array().unwrap();
    assert_eq!(commits.len(), 2);
    assert_eq!(commits[0]["short"], SHA_B[..7]);
    assert!(commits[0]["at"].as_f64().unwrap() >= commits[1]["at"].as_f64().unwrap());
    assert!(commits[0]["url"]
        .as_str()
        .unwrap()
        .starts_with("https://github.com/ada/site/commit/"));
    assert!(p["total_counted_s"].as_f64().unwrap() > 0.0);
    assert!(p["week_agent_s"].as_f64().unwrap() > 0.0);
    assert!(p["languages"].is_array() && p["classes"].is_array());

    // A name with no slash needs no encoding either.
    let plain = ada.get("/api/app/project?name=project:v1:0000000000000000000000000000000000000000000000000000000000000012").await;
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
    for path in [
        "/api/app/project?name=project%3Av1%3A0000000000000000000000000000000000000000000000000000000000000012",
        "/api/app/project?name=nope",
        "/api/app/project?name=",
        "/api/app/project",
    ] {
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

    assert_eq!(
        ada.get("/api/app/project?name=project%3Av1%3A0000000000000000000000000000000000000000000000000000000000000012").await.status,
        StatusCode::OK
    );
    app.finish().await;
}

#[tokio::test]
async fn real_history_range_and_project_totals_reconcile_without_invented_dimensions() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    seed_ada(&app, &mut ada).await;
    let response = ada.get("/api/app/dashboard").await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    let d = response.json();
    let history = &d["history"];
    assert!(!history.as_array().unwrap().is_empty());
    assert!(
        (sum(history, "counted_s")
            - d["buckets"]["human_only_s"].as_f64().unwrap()
            - d["buckets"]["human_agent_s"].as_f64().unwrap())
        .abs()
            < 1e-6
    );
    assert!((sum(history, "agent_s") - d["totals"]["agent_s"].as_f64().unwrap()).abs() < 1e-6);
    assert!(history
        .as_array()
        .unwrap()
        .iter()
        .all(|e| e["language"] == "" && e["editor"] == ""));
    assert!(history
        .as_array()
        .unwrap()
        .iter()
        .all(|e| e["hour"].as_u64().unwrap() < 24));
    assert_eq!(d["accounting_revision"], "accounting-v1");
    assert_eq!(d["coverage_policy"], "present-lookback-60s-v1");
    let yesterday = Utc::now().date_naive().pred_opt().unwrap();
    let q = format!(
        "/api/app/dashboard?start_date={yesterday}&end_date={yesterday}&project=project%3Av1%3A0000000000000000000000000000000000000000000000000000000000000012"
    );
    let scoped = ada.get(&q).await.json();
    assert_eq!(scoped["days"].as_array().unwrap().len(), 1);
    assert_eq!(scoped["days"][0]["date"], yesterday.to_string());
    assert!(
        (sum(&scoped["history"], "counted_s") - scoped["days"][0]["counted_s"].as_f64().unwrap())
            .abs()
            < 1e-6
    );
    let project = ada
        .get(&format!(
            "/api/app/project?name=project%3Av1%3A0000000000000000000000000000000000000000000000000000000000000012&start_date={yesterday}&end_date={yesterday}"
        ))
        .await
        .json();
    assert_eq!(project["buckets"], scoped["buckets"]);
    for path in [
        "/api/app/dashboard?start_date=garbage",
        "/api/app/dashboard?start_date=2020-01-01",
        "/api/app/dashboard?start_date=2026-11-28&end_date=2026-11-01",
        "/api/app/dashboard?end_date=9999-01-01",
    ] {
        let r = ada.get(path).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{path}: {}", r.body);
        assert_json_no_store(&r);
    }
    assert_eq!(
        ada.get("/api/app/dashboard?device_id=999999999")
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    app.finish().await;
}

#[tokio::test]
async fn today_timeline_overlap_input_and_heartbeat_dimensions_come_from_real_events() {
    use parallax_core::event::Class;
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada Lovelace", "ada@example.com").await;
    let token = ada.pair("actual-laptop").await;
    // UTC yesterday avoids a clock-dependent failure near today's midnight.
    let base = (now() / DAY).floor() * DAY - DAY + 12. * 3600.;
    let mut c = Chain::default();
    c.push(
        base,
        Some("project:v1:0000000000000000000000000000000000000000000000000000000000000012"),
        Kind::Focus {
            class: Class::Editor,
        },
    );
    c.push(
        base + 60.,
        None,
        Kind::Present {
            input: Some("fffffffffffffff".into()),
        },
    );
    c.push(
        base + 60.,
        Some("project:v1:0000000000000000000000000000000000000000000000000000000000000012"),
        Kind::Heartbeat {
            at: base + 60.,
            editor: Some("VS Code".into()),
            language: Some("Rust".into()),
            category: None,
            path: None,
            write: true,
            ai_lines: None,
            human_lines: None,
        },
    );
    c.push_from(
        base + 60.,
        Some("project:v1:0000000000000000000000000000000000000000000000000000000000000012"),
        "claude-code",
        Kind::AgentStart {
            session: "s1".into(),
        },
    );
    c.push(
        base + 120.,
        None,
        Kind::Present {
            input: Some("fffffffffffffff".into()),
        },
    );
    c.push(
        base + 120.,
        Some("project:v1:0000000000000000000000000000000000000000000000000000000000000012"),
        Kind::Heartbeat {
            at: base + 120.,
            editor: Some("VS Code".into()),
            language: Some("Rust".into()),
            category: None,
            path: None,
            write: true,
            ai_lines: None,
            human_lines: None,
        },
    );
    c.push_from(
        base + 180.,
        Some("project:v1:0000000000000000000000000000000000000000000000000000000000000012"),
        "claude-code",
        Kind::ReplyDone {
            session: "s1".into(),
            reply_words: 0,
            tools: 0,
            files_changed: 0,
            model: None,
        },
    );
    assert_eq!(upload(&app, &token, c.take()).await.status, StatusCode::OK);
    let d = ada.get("/api/app/dashboard").await.json();
    assert!(d["buckets"]["human_agent_s"].as_f64().unwrap() > 0.);
    assert!(d["history"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["language"] == "Rust" && e["editor"] == "VS Code"));
    let reported: f64 = d["history"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["language"] == "Rust")
        .map(|e| e["counted_s"].as_f64().unwrap())
        .sum();
    assert!(reported > 0. && reported <= 120.);
    assert_eq!(d["today_detail"]["agent"], serde_json::json!([]));
    assert!(
        d["today_detail"]["you"].is_null(),
        "missing today's capability is not fabricated zero input"
    );
    app.finish().await;
}

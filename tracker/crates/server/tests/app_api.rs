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
const ROUTES: [&str; 5] = ["/api/app/me", "/api/app/dashboard", "/api/app/project?name=ada%2Fsite", "/api/app/project", "/api/app/prompts"];

fn commit(sha: &str, files: u32, added: u32, removed: u32) -> Kind {
    Kind::Commit { sha: sha.into(), files, added, removed, authored: None, committed: None, via: None, changes: vec![], replaces: None, not_before: None }
}

fn assert_json_no_store(r: &Resp) {
    let ct = r.headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("");
    assert!(ct.starts_with("application/json"), "content type {ct:?}: {}", r.body);
    assert_eq!(r.headers[header::CACHE_CONTROL].to_str().unwrap(), "no-store");
}

/// Ada, in UTC, with a prompt and its reply (agent time), one editing stretch and two commits, all yesterday.
async fn seed_ada(app: &TestApp, ada: &mut Browser<'_>) -> String {
    ada.sign_in("Ada Lovelace", "ada@example.com").await;
    app.exec("UPDATE users SET timezone = 'UTC' WHERE username = 'ada'").await;
    let token = ada.pair("ada-laptop").await;
    let base = (now() / DAY).floor() * DAY - DAY;
    let mut c = Chain::default();
    c.prompt(base + 36_000.0, Some("ada/site"), "claude-code");
    c.push_from(base + 36_010.0, Some("ada/site"), "claude-code", Kind::AgentStart { session: "s1".into() });
    c.reply(base + 36_100.0, Some("ada/site"), "claude-code");
    c.editing("ada/site", base + 39_600.0, base + 43_200.0);
    c.push(base + 43_300.0, Some("ada/site"), commit(SHA_A, 3, 12, 4));
    c.push(base + 43_400.0, Some("ada/site"), commit(SHA_B, 1, 1, 0));
    assert_eq!(upload(app, &token, c.take()).await.status, StatusCode::OK);
    day_of(base)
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
    let fixture_day = seed_ada(&app, &mut ada).await;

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
    let fixture = days.iter().find(|day| day["date"] == fixture_day).expect("fixture day is in dashboard range");
    assert!(fixture["counted_s"].as_f64().unwrap() > 0.0, "{}", d);
    assert_eq!(fixture["agent_s"].as_f64(), Some(90.0), "{}", d);
    let counted = sum(&d["days"], "counted_s");
    assert!((d["all_time_counted_s"].as_f64().unwrap() - counted).abs() < 1e-6, "{}", d);
    let last_week: Vec<Value> = days[23..].to_vec();
    assert!((d["week"]["counted_s"].as_f64().unwrap() - sum(&Value::Array(last_week.clone()), "counted_s")).abs() < 1e-6);
    assert!((d["week"]["agent_s"].as_f64().unwrap() - sum(&Value::Array(last_week), "agent_s")).abs() < 1e-6);
    assert_eq!(d["projects"][0]["name"], "ada/site");
    assert!(d["classes"].as_array().unwrap().iter().all(|c| ["typing", "reading", "editing", "testing", "terminal", "bridge", "trip", "other"].contains(&c["id"].as_str().unwrap())));
    assert!(d["languages"].is_array());
    assert!(d["today_spans"].is_array());
    let detail = &d["today_detail"];
    assert_eq!(detail["timezone"], "UTC");
    assert_eq!(detail["day_end_ts"].as_f64().unwrap() - detail["day_start_ts"].as_f64().unwrap(), DAY);
    assert!(detail["agent"].as_array().unwrap().is_empty(), "yesterday's agent runs are not shown today");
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
async fn todays_timeline_and_projects_use_elapsed_unioned_intervals_for_the_owner() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada Lovelace", "ada@example.com").await;
    ada.pair("first").await;
    ada.pair("second").await;

    // A timezone which is always near noon at test time avoids a race with the new day.
    let utc = (now() / 3600.0).floor() as i32 % 24;
    let offset = (12 - utc + 12).rem_euclid(24) - 12;
    let zone = if offset <= 0 { format!("Etc/GMT+{}", -offset) } else { format!("Etc/GMT-{offset}") };
    app.exec(&format!("UPDATE users SET timezone = '{zone}' WHERE username = 'ada'")).await;
    let t = now().floor() - 600.0;
    app.exec(&format!(
        "INSERT INTO projects (user_id,id,repo_url,private_repo_url,first_seen,last_seen,hidden,archived)
         SELECT id,'ada/parked','https://github.com/ada/parked','https://forge.example.org/ada/parked',{t},{t},true,true FROM users WHERE username = 'ada';
         INSERT INTO spans (device_id,user_id,start_ts,end_ts,project,class,rule)
         SELECT id,user_id,{t},{t}+180,'ada/parked','editing','V9' FROM devices WHERE name = 'first'
         UNION ALL SELECT id,user_id,{t}+10,{t}+70,'ada/parked','editing','V9' FROM devices WHERE name = 'second'
         UNION ALL SELECT id,user_id,{t}+180,{t}+240,NULL,'terminal','V9' FROM devices WHERE name = 'first';
         INSERT INTO agent_spans (device_id,user_id,start_ts,end_ts,project)
         SELECT id,user_id,{t}+90,{t}+150,'ada/parked' FROM devices WHERE name = 'first'
         UNION ALL SELECT id,user_id,{t}+120,{t}+200,'ada/parked' FROM devices WHERE name = 'second';"
    )).await;
    let r = ada.get("/api/app/dashboard").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_json_no_store(&r);
    let d = r.json();
    let detail = &d["today_detail"];
    let duration = |p: &Value| (p["end_h"].as_f64().unwrap() - p["start_h"].as_f64().unwrap()) * 3600.0;
    let human = d["today_spans"].as_array().unwrap().iter().map(duration).sum::<f64>();
    assert!((human - 240.0).abs() < 1e-6);
    assert_eq!(d["today"]["counted_s"].as_f64(), Some(240.0));
    assert!((d["today"]["agent_s"].as_f64().unwrap() - 110.0).abs() < 1e-6);
    let agent = detail["agent"].as_array().unwrap();
    assert_eq!(agent.len(), 1);
    assert!((duration(&agent[0]) - 110.0).abs() < 1e-6);
    assert_eq!(agent[0].as_object().unwrap().len(), 2, "no tool, project, or device metadata");
    let projects = detail["projects"].as_array().unwrap();
    assert_eq!(projects[0]["name"], "ada/parked", "archived history is retained");
    assert_eq!(projects[0]["repo_url"], "https://forge.example.org/ada/parked");
    assert_eq!(projects[0]["repo_suggested"], false);
    assert_eq!(projects[0]["seconds"].as_f64(), Some(180.0));
    assert_eq!(projects[1]["name"], "");
    assert_eq!(projects[1]["seconds"].as_f64(), Some(60.0));
    assert_eq!(projects[1]["linkable"], false);

    let mut bob = app.browser();
    bob.sign_in("Bob Builder", "bob@example.com").await;
    let bob = bob.get("/api/app/dashboard?user=ada").await.json();
    assert!(bob["today_detail"]["projects"].as_array().unwrap().is_empty());
    assert!(bob["today_detail"]["agent"].as_array().unwrap().is_empty());
    app.finish().await;
}

#[tokio::test]
async fn one_user_cannot_see_another_users_project() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    let _fixture_day = seed_ada(&app, &mut ada).await;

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

fn prompt(words: usize) -> Kind {
    Kind::Prompt { words, pasted: false, model: None, session: "s1".into(), shape: None, version: None, via: None }
}

fn day_of(t: f64) -> String {
    chrono::DateTime::from_timestamp(t as i64, 0).unwrap().date_naive().to_string()
}

/// Ada, in UTC, with prompts on the day before yesterday and yesterday:
/// claude-code on ada/site (10, 20 words, yesterday; 3 words, the day before), codex on ada/site (6 words, yesterday),
/// claude-code on ada/other (4 words, yesterday). That is 5 prompts and 43 words, 4 prompts and 39 words on ada/site.
async fn seed_prompts(app: &TestApp, ada: &mut Browser<'_>) -> (String, String) {
    ada.sign_in("Ada Lovelace", "ada@example.com").await;
    app.exec("UPDATE users SET timezone = 'UTC' WHERE username = 'ada'").await;
    let token = ada.pair("ada-laptop").await;
    let today = (now() / DAY).floor() * DAY;
    let (before, yest) = (today - 2.0 * DAY, today - DAY);
    let mut c = Chain::default();
    c.push_from(before + 36_000.0, Some("ada/site"), "claude-code", prompt(3));
    c.push_from(yest + 36_000.0, Some("ada/site"), "claude-code", prompt(10));
    c.push_from(yest + 36_100.0, Some("ada/site"), "claude-code", prompt(20));
    c.push_from(yest + 36_200.0, Some("ada/site"), "codex", prompt(6));
    c.push_from(yest + 36_300.0, Some("ada/other"), "claude-code", prompt(4));
    assert_eq!(upload(app, &token, c.take()).await.status, StatusCode::OK);
    (day_of(before), day_of(yest))
}

#[tokio::test]
async fn prompts_report_counts_per_tool_and_day_and_average_words() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    let (before, yest) = seed_prompts(&app, &mut ada).await;
    let today = day_of(now());

    let r = ada.get(&format!("/api/app/prompts?from={before}&to={today}")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_json_no_store(&r);
    let p = r.json();
    assert_eq!(p["from"], before);
    assert_eq!(p["to"], today);
    assert!(p["project"].is_null());
    assert_eq!(p["reported"], true);
    assert_eq!(p["total_prompts"], 5);
    assert_eq!(p["avg_words"].as_f64().unwrap(), 43.0 / 5.0);
    assert_eq!(
        p["per_tool"],
        serde_json::json!([
            { "id": "claude-code", "name": "Claude Code", "prompts": 4 },
            { "id": "codex", "name": "Codex", "prompts": 1 }
        ])
    );
    // Oldest first, zero-filled through today.
    assert_eq!(
        p["per_day"],
        serde_json::json!([
            { "date": before, "prompts": 1 },
            { "date": yest, "prompts": 4 },
            { "date": today, "prompts": 0 }
        ])
    );
    assert!(p["generated_at"].as_f64().unwrap() > 0.0);

    // With no range given, the window is the last 30 days ending today.
    let d = ada.get("/api/app/prompts").await.json();
    assert_eq!(d["from"], day_of(now() - 29.0 * DAY));
    assert_eq!(d["to"], today);
    assert_eq!(d["per_day"].as_array().unwrap().len(), 30);
    assert_eq!(d["total_prompts"], 5);
    app.finish().await;
}

#[tokio::test]
async fn prompts_filter_by_project() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    seed_prompts(&app, &mut ada).await;
    let (since, today) = (day_of(now() - 60.0 * DAY), day_of(now()));

    let p = ada.get(&format!("/api/app/prompts?from={since}&to={today}&project=ada%2Fsite")).await.json();
    assert_eq!(p["project"], "ada/site");
    assert_eq!(p["total_prompts"], 4);
    assert_eq!(p["avg_words"].as_f64().unwrap(), 39.0 / 4.0);
    assert_eq!(p["per_tool"].as_array().unwrap().len(), 2);
    assert_eq!(p["per_tool"][0]["prompts"], 3);

    // An empty project name means every project.
    let all = ada.get(&format!("/api/app/prompts?from={since}&to={today}&project=")).await.json();
    assert!(all["project"].is_null());
    assert_eq!(all["total_prompts"], 5);

    let none = ada.get(&format!("/api/app/prompts?from={since}&to={today}&project=ada%2Fnope")).await.json();
    assert_eq!(none["reported"], false);
    assert_eq!(none["per_tool"], serde_json::json!([]));
    app.finish().await;
}

#[tokio::test]
async fn an_empty_range_reports_nothing_and_zero_fills_days() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    seed_prompts(&app, &mut ada).await;

    let r = ada.get("/api/app/prompts?from=2000-01-01&to=2000-01-03").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let p = r.json();
    assert_eq!(p["reported"], false);
    assert!(p["total_prompts"].is_null());
    assert!(p["avg_words"].is_null());
    assert_eq!(p["per_tool"], serde_json::json!([]));
    assert_eq!(
        p["per_day"],
        serde_json::json!([
            { "date": "2000-01-01", "prompts": 0 },
            { "date": "2000-01-02", "prompts": 0 },
            { "date": "2000-01-03", "prompts": 0 }
        ])
    );
    app.finish().await;
}

#[tokio::test]
async fn rows_without_word_counts_leave_the_average_out() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    seed_prompts(&app, &mut ada).await;
    let (since, today) = (day_of(now() - 60.0 * DAY), day_of(now()));
    let range = format!("/api/app/prompts?from={since}&to={today}");

    // The codex row (6 words) is one that never had its words counted.
    app.exec("UPDATE user_tool_days SET prompt_words = NULL WHERE harness = 'codex'").await;
    let p = ada.get(&range).await.json();
    assert_eq!(p["total_prompts"], 5);
    assert_eq!(p["avg_words"].as_f64().unwrap(), 37.0 / 4.0);

    app.exec("UPDATE user_tool_days SET prompt_words = NULL").await;
    let p = ada.get(&range).await.json();
    assert_eq!(p["reported"], true);
    assert_eq!(p["total_prompts"], 5);
    assert!(p["avg_words"].is_null());
    app.finish().await;
}

#[tokio::test]
async fn a_bad_range_is_a_json_400() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    seed_prompts(&app, &mut ada).await;

    for path in [
        "/api/app/prompts?from=yesterday",
        "/api/app/prompts?to=2026-13-01",
        "/api/app/prompts?from=2026-03-02&to=2026-03-01",
        "/api/app/prompts?from=2000-01-01&to=2001-01-02",
    ] {
        let r = ada.get(path).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{path}: {}", r.body);
        assert_json_no_store(&r);
        assert!(r.json()["error"].is_string(), "{path}");
    }

    // 366 days counted inclusively is the most a request may ask for.
    let ok = ada.get("/api/app/prompts?from=2000-01-01&to=2000-12-31").await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.body);
    assert_eq!(ok.json()["per_day"].as_array().unwrap().len(), 366);
    app.finish().await;
}

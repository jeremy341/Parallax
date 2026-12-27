//! Submissions and review from end to end. All data here is made up.

mod common;

use std::path::PathBuf;

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, Method, Request, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use common::{user_id, Browser, Resp, TestApp};
use parallax_server::{accounts, programs, submissions, util::now};
use serde_json::{json, Value};

const DAY: f64 = 86_400.0;
const H: f64 = 3600.0;

struct Person<'a> {
    browser: Browser<'a>,
    id: i64,
    username: String,
    token: String,
    csrf: String,
}

impl Person<'_> {
    async fn get(&mut self, path: &str) -> Resp {
        self.browser.get(path).await
    }

    async fn read(&mut self, path: &str) -> Value {
        let res = self.get(path).await;
        assert_eq!(res.status, StatusCode::OK, "{path}: {}", res.body);
        res.json()
    }

    /// A JSON write, with the session's token unless the body brings its own.
    async fn send(&mut self, path: &str, mut body: Value) -> Resp {
        if body.get("csrf").is_none() {
            body["csrf"] = json!(self.csrf);
        }
        let app = self.browser.app;
        let cookies = self.browser.jar.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
        let req = Request::post(path)
            .header(header::COOKIE, cookies)
            .header(header::ORIGIN, &app.url)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        app.send(req).await
    }

    async fn write(&mut self, path: &str, body: Value) -> Value {
        let res = self.send(path, body).await;
        assert_eq!(res.status, StatusCode::OK, "{path}: {}", res.body);
        res.json()
    }
}

async fn person<'a>(app: &'a TestApp, name: &str, role: &str) -> Person<'a> {
    let mut browser = app.browser();
    let username = name.to_lowercase();
    browser.sign_in(name, &format!("{username}@example.test")).await;
    let token = browser.pair("laptop").await;
    if role != "user" {
        accounts::grant(&app.st.pool, None, &username, role, "test").await.unwrap();
    }
    let id = user_id(app, &username).await;
    let csrf = browser.get("/api/app/me").await.json()["csrf"].as_str().unwrap().to_string();
    Person { browser, id, username, token, csrf }
}

/// Midnight UTC `n` days ago.
fn ago(n: f64) -> f64 {
    ((now() / DAY).floor() - n) * DAY
}

fn date(ts: f64) -> String {
    chrono::DateTime::from_timestamp(ts as i64, 0).unwrap().format("%Y-%m-%d").to_string()
}

/// Counted time on a project, as credit would have stored it.
async fn counted(app: &TestApp, p: &Person<'_>, project: &str, start: f64, end: f64) {
    app.exec(&format!(
        "INSERT INTO projects (user_id, id, repo_url, first_seen, last_seen)
         VALUES ({id}, '{project}', 'https://github.com/{project}', {start}, {end})
         ON CONFLICT (user_id, id) DO UPDATE SET last_seen = GREATEST(projects.last_seen, {end}), first_seen = LEAST(projects.first_seen, {start});
         INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule)
         SELECT id, user_id, {start}, {end}, '{project}', 'editing', 'v11' FROM devices WHERE user_id = {id}",
        id = p.id
    ))
    .await;
}

/// An open program named `slug`, set up by an admin through the settings endpoint.
async fn program(app: &TestApp, admin: &mut Person<'_>, slug: &str, second_look: bool) {
    programs::create(&app.st.pool, None, slug, &slug.to_uppercase(), "test").await.unwrap();
    admin
        .write(&format!("/api/app/review/programs/{slug}"), json!({ "open": true, "second_look": second_look, "about": "Build something." }))
        .await;
}

fn form(program: &str, project: &str, claimed: f64) -> Value {
    json!({
        "program": program, "title": "A site", "description": "What it does.\nAnd how.",
        "repo_url": format!("https://github.com/{project}"), "demo_url": "https://example.test/demo",
        "projects": [project], "from": date(ago(10.0)), "to": date(ago(1.0)), "claimed_secs": claimed as i64, "agree": true
    })
}

async fn submit(p: &mut Person<'_>, program: &str, project: &str, claimed: f64) -> i64 {
    p.write("/api/app/submissions", form(program, project, claimed)).await["id"].as_i64().unwrap()
}

fn base(id: i64) -> String {
    format!("/api/app/review/submissions/{id}")
}

async fn version(p: &mut Person<'_>, id: i64) -> i64 {
    p.read(&base(id)).await["version"].as_i64().unwrap()
}

/// A decision on the version the reviewer sees now.
async fn decide(p: &mut Person<'_>, id: i64, mut body: Value) -> Resp {
    if body.get("version").is_none() {
        body["version"] = json!(version(p, id).await);
    }
    p.send(&format!("{}/decision", base(id)), body).await
}

async fn second(p: &mut Person<'_>, id: i64, agree: bool, note: &str) -> Resp {
    let v = version(p, id).await;
    p.send(&format!("{}/second", base(id)), json!({ "agree": agree, "note": note, "version": v })).await
}

fn approve() -> Value {
    json!({ "outcome": "approved" })
}

fn reject() -> Value {
    json!({ "outcome": "rejected", "reasons": ["outside_rules"], "message": "This program is for games." })
}

fn ok(res: &Resp) -> Value {
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    res.json()
}

fn ids(list: &Value) -> Vec<&str> {
    list.as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect()
}

fn never_told(body: &str) {
    for secret in ["second_look", "Rev", "@rev", "secret note", "second look", "Held", "Sent back", "history", "\"notes\"", "held"] {
        assert!(!body.contains(secret), "a participant is told {secret}: {body}");
    }
}

#[tokio::test]
async fn a_submission_goes_from_the_form_to_a_decision_an_appeal_and_its_answer() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let mut boss = person(&app, "Boss", "admin").await;
    let mut ada = person(&app, "Ada", "user").await;
    let mut rev = person(&app, "Rev", "reviewer").await;
    let mut kim = person(&app, "Kim", "reviewer").await;

    let home = ada.read("/api/app/submissions").await;
    assert_eq!((home["enabled"].as_bool(), ada.read("/api/app/me").await["submissions"].as_bool()), (Some(false), Some(false)));
    program(&app, &mut boss, "games", true).await;
    counted(&app, &ada, "ada/site", ago(3.0) + 10.0 * H, ago(3.0) + 13.0 * H).await;

    let me = ada.read("/api/app/me").await;
    assert_eq!((me["submissions"].as_bool(), me["reviews"].as_bool()), (Some(true), Some(false)));
    assert_eq!(rev.read("/api/app/me").await["reviews"], true);
    let home = ada.read("/api/app/submissions").await;
    assert_eq!(home["programs"][0], json!({ "slug": "games", "name": "GAMES", "about": "Build something." }));
    assert_eq!(home["projects"][0]["id"], "ada/site");

    let preview = format!("/api/app/submissions/preview?projects=ada/site&from={}&to={}", date(ago(10.0)), date(ago(1.0)));
    let seen = ada.read(&preview).await;
    assert_eq!((seen["counted_secs"].as_i64(), seen["used_secs"].as_i64(), seen["available_secs"].as_i64()), (Some(10800), Some(0), Some(10800)));
    assert_eq!(seen["days"], json!([{ "day": date(ago(3.0)), "secs": 10800 }]));

    let id = submit(&mut ada, "games", "ada/site", 2.0 * H).await;
    assert_eq!(ada.read(&preview).await["available_secs"], 0, "what is sent cannot be claimed again");
    let mine = ada.read(&format!("/api/app/submissions/{id}")).await;
    assert_eq!((mine["status"].as_str(), mine["counted_secs"].as_i64(), mine["claimed_secs"].as_i64()), (Some("waiting"), Some(10800), Some(7200)));
    assert_eq!(mine["can"], json!({ "edit": false, "withdraw": true, "appeal": false }));

    let queue = rev.read("/api/app/review/queue").await;
    assert_eq!((queue["counts"]["waiting"].as_i64(), queue["rows"][0]["username"].as_str()), (Some(1), Some("ada")));
    assert_eq!(queue["programs"], json!([{ "slug": "games", "name": "GAMES" }]));
    assert!(queue["oldest_ms"].as_i64().unwrap() > 0);
    assert_eq!(rev.write("/api/app/review/next", json!({})).await["id"], id);
    assert_eq!(rev.read("/api/app/review/queue?show=mine").await["rows"][0]["claim"]["mine"], true);

    rev.write(&format!("{}/notes", base(id)), json!({ "body": "secret note" })).await;
    let work = rev.read(&base(id)).await;
    assert_eq!(work["person"]["username"], "ada");
    assert_eq!((work["person"]["site_reviewer_link"].as_bool(), work["person"]["computers"].as_i64()), (Some(true), Some(1)));
    assert_eq!((work["counted_now_secs"].as_i64(), work["kinds"][0]["secs"].as_i64(), work["days"][0]["secs"].as_i64()),
               (Some(10800), Some(10800), Some(10800)));
    assert_eq!(work["can"], json!({ "claim": true, "decide": true, "second": false, "reopen": false }));
    assert_eq!(work["github"], json!({ "state": "off", "repos": [] }));
    assert!(ids(&work["checks"]).contains(&"blind_device"), "{}", work["checks"]);
    assert!(ids(&work["clear"]).contains(&"copied_record"), "{}", work["clear"]);
    assert_eq!(work["notes"][0]["by"], "rev");

    let start = work["start_ms"].as_i64().unwrap();
    let cut = json!({ "start_ms": work["stretches"][0]["start_ms"], "end_ms": work["stretches"][0]["start_ms"].as_i64().unwrap() + 7_200_000,
                      "reason": "other_work" });
    for (bad, why) in [
        (json!({ "outcome": "approved", "approved_secs": 7201 }), "more than claimed"),
        (json!({ "outcome": "approved", "cuts": [cut], "approved_secs": 3601, "reasons": ["other_work"], "message": "m" }), "more than left"),
        (json!({ "outcome": "approved", "approved_secs": 3600, "message": "m" }), "fewer without a reason"),
        (json!({ "outcome": "approved", "approved_secs": 3600, "reasons": ["other_work"] }), "fewer without a message"),
        (json!({ "outcome": "approved", "reasons": ["other_work"] }), "a reason for a full approval"),
        (json!({ "outcome": "changes", "reasons": ["not_own_work"], "message": "m" }), "a reason of another outcome"),
        (json!({ "outcome": "rejected", "reasons": ["not_own_work"] }), "no message"),
        (json!({ "outcome": "approved", "cuts": [{ "start_ms": start - 1, "end_ms": start + 1000, "reason": "other_work" }] }), "outside the dates"),
        (json!({ "outcome": "approved", "checks": ["copied_record"] }), "a check that did not fire"),
        (json!({ "outcome": "maybe" }), "no such outcome"),
    ] {
        let res = decide(&mut rev, id, bad).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{why}: {}", res.body);
        assert!(res.json()["error"].is_string());
    }
    let decision = json!({ "outcome": "approved", "cuts": [cut], "reasons": ["other_work"], "checks": ["blind_device"],
                           "message": "An hour of this was fine.", "note": "secret note" });
    assert_eq!(ok(&decide(&mut rev, id, decision).await)["status"], "approved");

    let res = ada.get(&format!("/api/app/submissions/{id}")).await;
    never_told(&res.body);
    let mine = ok(&res);
    assert_eq!((mine["status"].as_str(), mine["approved_secs"].as_i64()), (Some("approved"), Some(3600)));
    assert_eq!(mine["decision"]["reasons"], json!([{ "code": "other_work", "text": "Some time was on other work" }]));
    assert_eq!(mine["decision"]["cuts"][0]["text"], "Some time was on other work");
    assert_eq!(ids(&mine["decision"]["checks"]), ["blind_device"]);
    assert_eq!(mine["can"]["appeal"], true);
    assert!(mine["appeal_until_ms"].as_i64().unwrap() > mine["decision"]["at_ms"].as_i64().unwrap());
    assert_eq!(mine["timeline"].as_array().unwrap().iter().map(|e| e["by"].as_str().unwrap()).collect::<Vec<_>>(), ["you", "reviewer"]);
    let activity = ada.get("/api/app/activity").await.body;
    assert!(activity.contains("A reviewer looked at one of your submissions"), "{activity}");
    assert!(!activity.contains("rev\""), "{activity}");
    assert_eq!(app.count("SELECT count(*) FROM audit_log WHERE action = 'submission.view' AND target_user_id = $1", ada.id).await, 1);

    // The two hours left out as other work are free again; the decision keeps its copy of all three.
    let free = ada.read(&preview).await;
    assert_eq!((free["available_secs"].as_i64(), free["used_secs"].as_i64()), (Some(7200), Some(3600)));
    assert_eq!(app.count("SELECT jsonb_array_length(based_on->'stretches')::bigint FROM submission_decisions WHERE submission_id = $1", id).await, 1);
    assert_eq!(app.count("SELECT count(*) FROM submission_events WHERE submission_id = $1 AND mine = 'Approved with 1h'", id).await, 1);

    // Sending them again changes nothing about what was counted for the first.
    let other = submit(&mut ada, "games", "ada/site", 2.0 * H).await;
    assert_eq!(rev.read(&base(id)).await["counted_now_secs"], 10800);
    ada.write(&format!("/api/app/submissions/{other}/withdraw"), json!({})).await;

    ada.write(&format!("/api/app/submissions/{id}/appeal"), json!({ "text": "The two hours were this project." })).await;
    assert_eq!(ada.read(&preview).await["available_secs"], 0, "the appeal holds them again");
    let again = ada.send(&format!("/api/app/submissions/{id}/appeal"), json!({ "text": "Again." })).await;
    assert_eq!(again.status, StatusCode::CONFLICT, "{}", again.body);
    let queue = kim.read("/api/app/review/queue?show=appeal").await;
    assert_eq!((queue["counts"]["appeal"].as_i64(), queue["rows"][0]["appeal"].as_bool()), (Some(1), Some(true)));
    assert_eq!(rev.write("/api/app/review/next", json!({ "show": "appeal" })).await["id"], Value::Null, "not their own decision");
    let res = decide(&mut rev, id, approve()).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN, "{}", res.body);
    assert_eq!(kim.write("/api/app/review/next", json!({ "show": "appeal" })).await["id"], id);
    assert_eq!(kim.read(&base(id)).await["appeal"]["text"], "The two hours were this project.");
    assert_eq!(ok(&decide(&mut kim, id, approve()).await)["status"], "approved");
    let mine = ada.read(&format!("/api/app/submissions/{id}")).await;
    assert_eq!((mine["approved_secs"].as_i64(), mine["can"]["appeal"].as_bool()), (Some(7200), Some(false)));
    assert!(mine["appeal"]["answered_ms"].is_i64(), "{mine}");
    assert!(mine["timeline"].to_string().contains("Your appeal was answered"), "{mine}");

    let export = ada.get("/settings/export").await;
    assert_eq!(export.status, StatusCode::OK);
    never_told(export.body.split("\"submissions\":").nth(1).unwrap().split("\"events\":").next().unwrap());
    let export = export.json();
    assert_eq!(export["submissions"][0]["approved_secs"], 7200);
    assert_eq!(export["submissions"][0]["decisions"].as_array().unwrap().len(), 2);
    assert_eq!(export["submissions"][0]["appeals"][0]["text"], "The two hours were this project.");

    accounts::delete(&app.st.pool, ada.id).await.unwrap();
    for table in ["submissions", "submission_events", "submission_decisions", "submission_appeals", "submission_notes"] {
        assert_eq!(app.count(&format!("SELECT count(*) FROM {table} WHERE $1::bigint > 0"), 1).await, 0, "{table}");
    }
    app.finish().await;
}

#[tokio::test]
async fn a_second_reviewer_confirms_or_sends_back_before_the_participant_hears() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let mut boss = person(&app, "Boss", "admin").await;
    let mut ada = person(&app, "Ada", "user").await;
    let mut rev = person(&app, "Rev", "reviewer").await;
    let mut kim = person(&app, "Kim", "reviewer").await;
    program(&app, &mut boss, "games", true).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 3.0 * H).await;
    let id = submit(&mut ada, "games", "ada/site", H).await;

    assert_eq!(ok(&decide(&mut rev, id, reject()).await)["status"], "second_look");
    let res = ada.get(&format!("/api/app/submissions/{id}")).await;
    never_told(&res.body);
    let mine = ok(&res);
    assert_eq!((mine["status"].as_str(), &mine["decision"], mine["timeline"].as_array().unwrap().len()), (Some("waiting"), &Value::Null, 1));
    assert_eq!(mine["updated_ms"], mine["timeline"][0]["at_ms"], "nothing says something happened");
    let home = ada.get("/api/app/submissions").await;
    never_told(&home.body);

    let held = rev.read(&base(id)).await;
    assert_eq!((held["status"].as_str(), held["held"]["by"].as_str(), held["held"]["outcome"].as_str()),
               (Some("second_look"), Some("rev"), Some("rejected")));
    assert_eq!(held["can"], json!({ "claim": false, "decide": false, "second": false, "reopen": false }));
    assert_eq!(second(&mut rev, id, true, "").await.status, StatusCode::FORBIDDEN, "not their own first opinion");
    assert_eq!(decide(&mut kim, id, approve()).await.status, StatusCode::CONFLICT);
    assert_eq!(rev.write("/api/app/review/next", json!({ "show": "second_look" })).await["id"], Value::Null);
    assert_eq!(kim.write("/api/app/review/next", json!({ "show": "second_look" })).await["id"], id);
    assert_eq!(second(&mut kim, id, false, "").await.status, StatusCode::BAD_REQUEST, "sending back needs a note");
    assert_eq!(ok(&second(&mut kim, id, false, "It is a game, look at the demo.").await)["status"], "waiting");
    assert_eq!(ok(&decide(&mut rev, id, approve()).await)["status"], "second_look", "nobody slips past the one who sent it back");
    assert_eq!(ok(&second(&mut kim, id, false, "Look again.").await)["status"], "waiting");

    assert_eq!(ok(&decide(&mut rev, id, reject()).await)["status"], "second_look");
    assert_eq!(ok(&second(&mut kim, id, true, "").await)["status"], "rejected");
    let res = ada.get(&format!("/api/app/submissions/{id}")).await;
    assert!(!res.body.contains("Sent back") && !res.body.contains("look at the demo"), "{}", res.body);
    let mine = ok(&res);
    assert_eq!((mine["status"].as_str(), mine["decision"]["outcome"].as_str()), (Some("rejected"), Some("rejected")));
    // Neither the one who decided nor the one who confirmed answers the appeal.
    ada.write(&format!("/api/app/submissions/{id}/appeal"), json!({ "text": "It is a game." })).await;
    for p in [&mut rev, &mut kim] {
        assert_eq!(decide(p, id, approve()).await.status, StatusCode::FORBIDDEN);
    }
    assert_eq!(ok(&decide(&mut boss, id, approve()).await)["status"], "approved", "an answer to an appeal is not held");

    // Only an admin reopens, and the participant reads why.
    let reopen = format!("{}/reopen", base(id));
    assert_eq!(rev.send(&reopen, json!({ "reason": "x" })).await.status, StatusCode::NOT_FOUND);
    assert_eq!(boss.send(&reopen, json!({ "reason": "" })).await.status, StatusCode::BAD_REQUEST);
    boss.write(&reopen, json!({ "reason": "Decided by mistake." })).await;
    let mine = ada.read(&format!("/api/app/submissions/{id}")).await;
    assert_eq!((mine["status"].as_str(), &mine["decision"], &mine["approved_secs"]), (Some("waiting"), &Value::Null, &Value::Null));
    assert!(mine["timeline"].to_string().contains("Reopened: Decided by mistake."));

    // An account marked suspicious is always looked at twice, and so is the one in ten.
    app.exec(&format!("UPDATE users SET trust = 'suspicious' WHERE id = {}", ada.id)).await;
    assert_eq!(ok(&decide(&mut rev, id, approve()).await)["status"], "second_look");
    assert_eq!(ok(&second(&mut boss, id, true, "").await)["status"], "approved");
    app.finish().await;
}

#[tokio::test]
async fn an_appeal_goes_to_someone_with_no_part_in_any_decision_of_the_round() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let mut boss = person(&app, "Boss", "admin").await;
    let mut ada = person(&app, "Ada", "user").await;
    let mut rev = person(&app, "Rev", "reviewer").await;
    let mut kim = person(&app, "Kim", "reviewer").await;
    let mut lee = person(&app, "Lee", "reviewer").await;
    let mut sam = person(&app, "Sam", "reviewer").await;
    let mut joe = person(&app, "Joe", "reviewer").await;
    program(&app, &mut boss, "games", true).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 3.0 * H).await;
    let id = submit(&mut ada, "games", "ada/site", H).await;

    // Rev's decision is sent back, and Lee's is reopened.
    ok(&decide(&mut rev, id, reject()).await);
    ok(&second(&mut kim, id, false, "Look again.").await);
    ok(&decide(&mut lee, id, reject()).await);
    ok(&second(&mut kim, id, true, "").await);
    boss.write(&format!("{}/reopen", base(id)), json!({ "reason": "Decided by mistake." })).await;
    ok(&decide(&mut sam, id, reject()).await);
    ok(&second(&mut kim, id, true, "").await);
    ada.write(&format!("/api/app/submissions/{id}/appeal"), json!({ "text": "It is a game." })).await;

    for p in [&mut rev, &mut kim, &mut lee, &mut sam] {
        assert_eq!(p.write("/api/app/review/next", json!({ "show": "appeal" })).await["id"], Value::Null, "{}", p.username);
        let can = p.read(&base(id)).await["can"].clone();
        assert_eq!((&can["claim"], &can["decide"]), (&json!(false), &json!(false)), "{}", p.username);
        assert_eq!(p.send(&format!("{}/claim", base(id)), json!({})).await.status, StatusCode::CONFLICT, "{}", p.username);
        assert_eq!(decide(p, id, approve()).await.status, StatusCode::FORBIDDEN, "{}", p.username);
    }
    assert_eq!(joe.write("/api/app/review/next", json!({ "show": "appeal" })).await["id"], id);
    assert_eq!(ok(&decide(&mut joe, id, approve()).await)["status"], "approved");
    app.finish().await;
}

#[tokio::test]
async fn work_and_picture_requests_after_sending_are_not_looked_at() {
    let folder = Folder(std::env::temp_dir().join(format!("parallax-submissions-sent-test-{}-{}", std::process::id(), now())));
    let app = TestApp::with(&[("PARALLAX_PROOF_DIR", folder.0.to_str().unwrap())]).await;
    let mut boss = person(&app, "Boss", "admin").await;
    let mut ada = person(&app, "Ada", "user").await;
    program(&app, &mut boss, "games", true).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 2.0 * H).await;
    let id = submit(&mut ada, "games", "ada/site", H).await;
    let sent = ago(2.0);
    app.exec(&format!("UPDATE submissions SET submitted_at = to_timestamp({sent})")).await;
    // A long day and a large commit, both inside the dates and after sending.
    for hour in 0..13 {
        let at = ago(1.0) + hour as f64 * H;
        counted(&app, &ada, "ada/site", at, at + H).await;
    }
    commit(&app, &ada, "ada/site", "eeee555", ago(1.0) + 60.0, 9000).await;
    let c = app.st.pool.get().await.unwrap();
    let mut requests = Vec::new();
    for (at, reason, was_sent) in [(sent - 300.0, "random", "now()"), (sent + H, "overlap", "now()"), (sent + 2.0 * H, "no_output", "NULL")] {
        let insert = format!(
            "INSERT INTO proof_requests (user_id, device_id, reason, day, start_ts, end_ts, due_ts, sent_at)
             SELECT user_id, id, '{reason}', '{}', {at}, {}, 1, {was_sent} FROM devices WHERE user_id = {} RETURNING id",
            date(at), at + 600.0, ada.id
        );
        requests.push(c.query_one(&insert, &[]).await.unwrap().get::<_, i64>(0));
    }
    drop(c);

    boss.write(&format!("{}/recheck", base(id)), json!({})).await;
    let work = boss.read(&base(id)).await;
    for check in ["long_day", "large_commit", "proof_missed"] {
        assert!(!ids(&work["checks"]).contains(&check), "{check} in {}", work["checks"]);
    }
    assert_eq!(work["commits"], json!([]));
    let shown: Vec<i64> = work["proof"]["requests"].as_array().unwrap().iter().map(|r| r["id"].as_i64().unwrap()).collect();
    assert_eq!(shown, requests[..1], "one that starts before sending is kept");
    let later = requests[1];
    let at_ms = ((sent + H) * 1000.0) as i64;
    assert_eq!(boss.get(&format!("{}/pictures/{later}/{at_ms}", base(id))).await.status, StatusCode::NOT_FOUND);
    let res = boss.send(&format!("{}/proof/{later}", base(id)), json!({ "decision": "ok" })).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.body);
    app.finish().await;
}

#[tokio::test]
async fn one_in_ten_other_approvals_is_held_and_a_program_can_switch_holding_off() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 0);
    let mut boss = person(&app, "Boss", "admin").await;
    let mut ada = person(&app, "Ada", "user").await;
    program(&app, &mut boss, "games", true).await;
    program(&app, &mut boss, "tools", false).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 3.0 * H).await;
    counted(&app, &ada, "ada/tool", ago(2.0), ago(2.0) + 3.0 * H).await;
    let held = submit(&mut ada, "games", "ada/site", H).await;
    let straight = submit(&mut ada, "tools", "ada/tool", H).await;
    assert_eq!(ok(&decide(&mut boss, held, approve()).await)["status"], "second_look");
    assert_eq!(ok(&decide(&mut boss, straight, reject()).await)["status"], "rejected");
    app.finish().await;
}

#[tokio::test]
async fn claims_and_versions_keep_two_reviewers_from_judging_the_same_page() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let mut boss = person(&app, "Boss", "admin").await;
    let mut ada = person(&app, "Ada", "user").await;
    let mut rev = person(&app, "Rev", "reviewer").await;
    let mut kim = person(&app, "Kim", "reviewer").await;
    program(&app, &mut boss, "games", true).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 3.0 * H).await;
    let id = submit(&mut ada, "games", "ada/site", H).await;
    let claim = format!("{}/claim", base(id));

    let first = rev.write(&claim, json!({})).await;
    assert_eq!((first["claim"]["by"].as_str(), first["claim"]["mine"].as_bool()), (Some("rev"), Some(true)));
    rev.write(&claim, json!({})).await;
    let res = kim.send(&claim, json!({})).await;
    assert_eq!((res.status, res.json()["by"].as_str()), (StatusCode::CONFLICT, Some("rev")), "{}", res.body);
    assert_eq!(kim.write("/api/app/review/next", json!({})).await["id"], Value::Null);
    let res = decide(&mut kim, id, approve()).await;
    assert_eq!((res.status, res.json()["by"].as_str()), (StatusCode::CONFLICT, Some("rev")));
    assert_eq!(kim.read(&base(id)).await["can"]["decide"], false);

    kim.write(&claim, json!({ "take_over": true })).await;
    assert!(kim.read(&base(id)).await["history"].to_string().contains("Took over from rev"));
    assert_eq!(app.count("SELECT count(*) FROM audit_log WHERE action = 'submission.take_over' AND target_user_id = $1", ada.id).await, 1);
    kim.write(&format!("{}/release", base(id)), json!({})).await;
    assert_eq!(kim.read(&base(id)).await["claim"], Value::Null);
    // A claim runs out on its own.
    rev.write(&claim, json!({})).await;
    app.exec("UPDATE submissions SET claim_until = now() - interval '1 second'").await;
    kim.write(&claim, json!({})).await;
    kim.write(&format!("{}/release", base(id)), json!({})).await;

    let stale = version(&mut rev, id).await;
    rev.write(&format!("{}/recheck", base(id)), json!({})).await;
    assert!(version(&mut rev, id).await > stale);
    let res = decide(&mut rev, id, json!({ "outcome": "approved", "version": stale })).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);
    assert_eq!(ok(&decide(&mut rev, id, approve()).await)["status"], "approved");
    assert_eq!(decide(&mut kim, id, approve()).await.status, StatusCode::CONFLICT, "already decided");
    assert_eq!(kim.send(&format!("{}/recheck", base(id)), json!({})).await.status, StatusCode::CONFLICT);
    app.finish().await;
}

#[tokio::test]
async fn one_stretch_goes_into_one_submission_even_when_two_are_sent_at_once() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let mut boss = person(&app, "Boss", "admin").await;
    let mut ada = person(&app, "Ada", "user").await;
    program(&app, &mut boss, "games", true).await;
    program(&app, &mut boss, "tools", true).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 2.0 * H).await;

    let cookies = ada.browser.jar.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
    let request = |program: &str| {
        let mut body = form(program, "ada/site", 2.0 * H);
        body["csrf"] = json!(ada.csrf);
        Request::post("/api/app/submissions")
            .header(header::COOKIE, &cookies)
            .header(header::ORIGIN, &app.url)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    let (a, b) = tokio::join!(app.send(request("games")), app.send(request("tools")));
    let mut statuses = [a.status, b.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::BAD_REQUEST], "{} {}", a.body, b.body);
    let first = if a.status == StatusCode::OK { a.json() } else { b.json() }["id"].as_i64().unwrap();

    // Withdrawing frees the time, and so does "not accepted", until an appeal holds it again.
    ada.write(&format!("/api/app/submissions/{first}/withdraw"), json!({})).await;
    let second_one = submit(&mut ada, "tools", "ada/site", 2.0 * H).await;
    let mut rev = person(&app, "Rev", "reviewer").await;
    let mut kim = person(&app, "Kim", "reviewer").await;
    decide(&mut rev, second_one, reject()).await;
    ok(&second(&mut kim, second_one, true, "").await);
    counted(&app, &ada, "ada/site", ago(2.0), ago(2.0) + H).await;
    let third = submit(&mut ada, "games", "ada/site", 3.0 * H).await;
    ada.write(&format!("/api/app/submissions/{second_one}/appeal"), json!({ "text": "Please look again." })).await;
    let work = boss.read(&base(second_one)).await;
    assert_eq!((work["counted_secs"].as_i64(), work["stretches"].as_array().unwrap().len()), (Some(0), 0), "the third holds it now");
    let res = decide(&mut boss, second_one, approve()).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.body);
    assert_eq!(boss.read(&base(third)).await["counted_secs"], 3 * 3600);
    app.finish().await;
}

#[tokio::test]
async fn changes_asked_for_start_a_new_round() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let mut boss = person(&app, "Boss", "admin").await;
    let mut ada = person(&app, "Ada", "user").await;
    program(&app, &mut boss, "games", true).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 2.0 * H).await;
    let id = submit(&mut ada, "games", "ada/site", H).await;
    let resubmit = format!("/api/app/submissions/{id}/resubmit");
    assert_eq!(ada.send(&resubmit, form("games", "ada/site", H)).await.status, StatusCode::CONFLICT);
    let changes = json!({ "outcome": "changes", "reasons": ["readme_missing"], "message": "Add a README." });
    assert_eq!(ok(&decide(&mut boss, id, changes).await)["status"], "changes");
    let mine = ada.read(&format!("/api/app/submissions/{id}")).await;
    assert_eq!((mine["can"]["edit"].as_bool(), mine["can"]["appeal"].as_bool(), mine["decision"]["message"].as_str()),
               (Some(true), Some(false), Some("Add a README.")));
    let preview = format!("/api/app/submissions/preview?projects=ada/site&from={}&to={}&id={id}", date(ago(10.0)), date(ago(1.0)));
    assert_eq!(ada.read(&preview).await["available_secs"], 7200);
    ada.write(&resubmit, form("games", "ada/site", 2.0 * H)).await;
    let mine = ada.read(&format!("/api/app/submissions/{id}")).await;
    assert_eq!((mine["status"].as_str(), mine["round"].as_i64(), mine["claimed_secs"].as_i64(), &mine["decision"]),
               (Some("waiting"), Some(2), Some(7200), &Value::Null));
    app.finish().await;
}

#[tokio::test]
async fn each_person_reaches_only_what_is_theirs_to_see() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let mut boss = person(&app, "Boss", "admin").await;
    let mut ada = person(&app, "Ada", "user").await;
    let mut eve = person(&app, "Eve", "user").await;
    let mut gia = person(&app, "Gia", "user").await;
    let mut tom = person(&app, "Tom", "user").await;
    let mut rev = person(&app, "Rev", "reviewer").await;
    program(&app, &mut boss, "games", true).await;
    program(&app, &mut boss, "tools", true).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 2.0 * H).await;
    counted(&app, &rev, "rev/site", ago(3.0), ago(3.0) + 2.0 * H).await;

    // Settings are the admin's.
    let add = |who: &str| json!({ "username": who, "add": true });
    assert_eq!(rev.get("/api/app/review/programs").await.status, StatusCode::NOT_FOUND);
    assert_eq!(rev.send("/api/app/review/programs/games/reviewers", add("eve")).await.status, StatusCode::NOT_FOUND);
    assert_eq!(rev.send("/api/app/review/programs/games", json!({ "open": false, "second_look": true })).await.status, StatusCode::NOT_FOUND);
    boss.write("/api/app/review/programs/games/reviewers", add("gia")).await;
    boss.write("/api/app/review/programs/tools/reviewers", add("tom")).await;
    let settings = boss.read("/api/app/review/programs").await;
    assert_eq!(settings["programs"][0]["reviewers"], json!([{ "username": "gia", "name": "Gia" }]));

    let id = submit(&mut ada, "games", "ada/site", H).await;
    let own = submit(&mut rev, "games", "rev/site", H).await;
    let mine = format!("/api/app/submissions/{id}");

    for p in [&mut eve, &mut rev, &mut gia] {
        assert_eq!(p.get(&mine).await.status, StatusCode::NOT_FOUND, "{}: the participant's page is theirs alone", p.username);
        for action in ["withdraw", "appeal", "resubmit"] {
            let mut body = form("games", "ada/site", H);
            body["text"] = json!("x");
            let res = p.send(&format!("{mine}/{action}"), body).await;
            assert_eq!(res.status, StatusCode::NOT_FOUND, "{} {action}: {}", p.username, res.body);
        }
    }
    for p in [&mut ada, &mut eve, &mut tom] {
        assert_eq!(p.get(&base(id)).await.status, StatusCode::NOT_FOUND, "{}", p.username);
        for (path, body) in [
            ("claim", json!({})), ("release", json!({})), ("notes", json!({ "body": "x" })), ("recheck", json!({})),
            ("decision", json!({ "outcome": "approved", "version": 2 })), ("second", json!({ "agree": true, "version": 2 })),
            ("reopen", json!({ "reason": "x" })),
        ] {
            let res = p.send(&format!("{}/{path}", base(id)), body).await;
            assert_eq!(res.status, StatusCode::NOT_FOUND, "{} {path}: {}", p.username, res.body);
        }
    }
    for p in [&mut ada, &mut eve] {
        assert_eq!(p.get("/api/app/review/queue").await.status, StatusCode::NOT_FOUND);
        assert_eq!(p.send("/api/app/review/next", json!({})).await.status, StatusCode::NOT_FOUND);
    }
    assert_eq!(tom.read("/api/app/review/queue").await["rows"], json!([]));
    assert_eq!(tom.read("/api/app/review/queue?program=games").await["rows"], json!([]));
    assert_eq!(tom.write("/api/app/review/next", json!({ "program": "games" })).await["id"], Value::Null);
    let theirs = gia.read("/api/app/review/queue").await;
    assert_eq!((theirs["counts"]["waiting"].as_i64(), theirs["programs"].clone()), (Some(2), json!([{ "slug": "games", "name": "GAMES" }])));
    let work = gia.read(&base(id)).await;
    assert_eq!(work["person"]["site_reviewer_link"], false);
    for path in ["/api/app/review", "/api/app/review/@ada", "/api/app/review/@ada/proof", "/review/@ada"] {
        assert_eq!(gia.get(path).await.status, StatusCode::NOT_FOUND, "{path}");
    }

    // Nobody reviews their own, whatever their role.
    assert_eq!(rev.get(&base(own)).await.status, StatusCode::NOT_FOUND);
    assert_eq!(rev.send(&format!("{}/decision", base(own)), json!({ "outcome": "approved", "version": 2 })).await.status, StatusCode::NOT_FOUND);
    assert!(rev.read("/api/app/review/queue").await["rows"].as_array().unwrap().iter().all(|r| r["username"] != "rev"));

    // Signed out, banned, and a role taken away.
    let anonymous = app.browser().get(&base(id)).await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    boss.write("/api/app/review/programs/games/reviewers", json!({ "username": "gia", "add": false })).await;
    assert_eq!(gia.get(&base(id)).await.status, StatusCode::NOT_FOUND);
    app.exec("UPDATE users SET trust = 'banned' WHERE username IN ('rev', 'ada')").await;
    assert!(!rev.get(&base(id)).await.status.is_success());
    let res = ada.send("/api/app/submissions", form("games", "ada/site", H)).await;
    assert!(!res.status.is_success(), "{}", res.body);
    app.finish().await;
}

#[tokio::test]
async fn forms_are_checked_and_limited() {
    let app = TestApp::new().await;
    let mut boss = person(&app, "Boss", "admin").await;
    let mut ada = person(&app, "Ada", "user").await;
    program(&app, &mut boss, "games", true).await;
    counted(&app, &ada, "ada/site", ago(30.0), ago(30.0) + 2.0 * H).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 2.0 * H).await;

    let with = |field: &str, value: Value| {
        let mut body = form("games", "ada/site", H);
        body[field] = value;
        body
    };
    for (body, why) in [
        (with("title", json!("")), "no title"),
        (with("title", json!("x".repeat(121))), "long title"),
        (with("description", json!("x".repeat(4001))), "long description"),
        (with("repo_url", json!("javascript:alert(1)")), "not a web address"),
        (with("demo_url", json!("https://user:pw@example.test/")), "credentials"),
        (with("demo_url", json!(format!("https://example.test/{}", "a".repeat(500)))), "long address"),
        (with("projects", json!([])), "no projects"),
        (with("projects", json!(vec!["ada/site"; 21])), "too many"),
        (with("projects", json!(["eve/secret"])), "not their project"),
        (with("from", json!(date(ago(100.0)))), "more than 92 days"),
        (with("to", json!(date(ago(20.0)))), "backwards"),
        (with("claimed_secs", json!(59)), "under a minute"),
        (with("claimed_secs", json!(7201)), "more than counted"),
        (with("program", json!("nothing")), "no such program"),
        (with("agree", json!(false)), "not agreed"),
        (with("claimed_secs", json!("lots")), "wrong type"),
    ] {
        let res = ada.send("/api/app/submissions", body).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{why}: {}", res.body);
        assert!(res.json()["error"].is_string(), "{why}");
        assert_eq!(res.headers[header::CACHE_CONTROL], "no-store");
    }
    assert_eq!(ada.send("/api/app/submissions", with("csrf", json!("wrong"))).await.status, StatusCode::FORBIDDEN);
    let cross = Request::post("/api/app/submissions")
        .header(header::ORIGIN, "https://elsewhere.test")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{}"))
        .unwrap();
    assert_eq!(app.send(cross).await.status, StatusCode::FORBIDDEN);
    assert_eq!(app.count("SELECT count(*) FROM submissions WHERE user_id = $1", ada.id).await, 0);

    // Twenty open at once, each a minute.
    for _ in 0..20 {
        submit(&mut ada, "games", "ada/site", 60.0).await;
        app.exec("UPDATE submissions SET stretches = '[]'").await;
    }
    let res = ada.send("/api/app/submissions", form("games", "ada/site", 60.0)).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);
    app.finish().await;
}

/// A sample a minute with input once every `every` seconds.
async fn beat(app: &TestApp, p: &Person<'_>, start: f64, minutes: i64, every: i64) {
    let mask: u64 = (0..60).step_by(every as usize).fold(0, |m, s| m | 1 << s);
    let input = format!("{mask:015x}");
    app.exec(&format!(
        "INSERT INTO events (device_id, seq, ts, kind, body)
         SELECT d.id, 2000000 + n, {start} + 60 * n, 'present', jsonb_build_object('input', '{input}')
         FROM devices d, generate_series(1, {minutes}) n WHERE d.user_id = {}",
        p.id
    ))
    .await;
}

async fn commit(app: &TestApp, p: &Person<'_>, project: &str, sha: &str, ts: f64, added: i64) {
    app.exec(&format!(
        "INSERT INTO commits (user_id, project, sha, ts, files, added, removed) VALUES ({}, '{project}', '{sha}', {ts}, 1, {added}, 0)",
        p.id
    ))
    .await;
}

const SHA: &str = "abc1234def5678abc1234def5678abc1234def56";

async fn fake_github() -> String {
    async fn graphql(State(()): State<()>, Json(body): Json<Value>) -> Json<Value> {
        let v = &body["variables"];
        if v["owner"] == "gone" {
            return Json(json!({ "data": { "repository": null } }));
        }
        let mine = json!({ "oid": SHA, "additions": 40, "deletions": 0, "committedDate": "2026-06-02T05:31:00Z" });
        let mut repo = json!({ "visibility": "PUBLIC", "createdAt": "2020-01-01T00:00:00Z",
                               "parent": { "nameWithOwner": "them/template", "visibility": "PUBLIC" }, "readme": { "__typename": "Blob" } });
        if v["owner"] == "team" {
            let node = |sha: &str| json!({ "oid": sha, "additions": 40, "deletions": 0 });
            let nodes = [node(SHA), node("1111111111"), node("2222222222")];
            repo["defaultBranchRef"] = json!({ "target": { "history": { "pageInfo": { "hasNextPage": false }, "nodes": nodes } } });
        }
        for i in 0.. {
            let Some(sha) = v.get(format!("s{i}")).and_then(Value::as_str) else { break };
            repo[format!("c{i}")] = if sha == SHA { mine.clone() } else { Value::Null };
        }
        Json(json!({ "data": { "repository": repo } }))
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://127.0.0.1:{}/graphql", listener.local_addr().unwrap().port());
    let app = Router::new().route("/graphql", post(graphql)).with_state(());
    tokio::spawn(async move { axum::serve(listener, app).await });
    url
}

#[tokio::test]
async fn checks_and_github_say_what_they_noticed_and_only_cited_ones_reach_the_participant() {
    let api = fake_github().await;
    let app = TestApp::with(&[("PARALLAX_GITHUB_API", &api), ("PARALLAX_GITHUB_TOKEN", "ghp_synthetic")]).await;
    let _ = app.st.second_roll.set(|| 1);
    let mut boss = person(&app, "Boss", "admin").await;
    let mut ada = person(&app, "Ada", "user").await;
    let mut eve = person(&app, "Eve", "user").await;
    let mut gia = person(&app, "Gia", "user").await;
    program(&app, &mut boss, "games", true).await;
    boss.write("/api/app/review/programs/games/reviewers", json!({ "username": "gia", "add": true })).await;

    let start = ago(3.0) + 8.0 * H;
    // Twelve stretches that two accounts have to the millisecond.
    for k in 0..12 {
        let at = start + k as f64 * 600.0 + 0.125;
        counted(&app, &ada, "ada/site", at, at + 500.0).await;
        counted(&app, &eve, "ada/site", at, at + 500.0).await;
    }
    beat(&app, &ada, start, 120, 30).await;
    for p in [&ada, &eve] {
        commit(&app, p, "ada/site", SHA, start + 60.0, 40).await;
    }
    commit(&app, &ada, "ada/site", "dddd444", start + 120.0, 9000).await;
    app.exec(&format!(
        "INSERT INTO proof_requests (user_id, device_id, reason, day, start_ts, end_ts, due_ts)
         SELECT user_id, id, 'random', '{}', {start}, {}, 1 FROM devices WHERE user_id = {}",
        date(start), start + 600.0, ada.id
    ))
    .await;

    let theirs = submit(&mut eve, "games", "ada/site", H).await;
    let id = submit(&mut ada, "games", "ada/site", H).await;
    let work = boss.read(&base(id)).await;
    let found = ids(&work["checks"]);
    for check in ["regular_input", "copied_record", "shared_commits", "large_commit", "repo_elsewhere", "proof_missed"] {
        assert!(found.contains(&check), "{check} in {found:?}");
    }
    assert!(ids(&work["clear"]).contains(&"regular_prompts") && !ids(&work["clear"]).contains(&"repo_fork"), "{}", work["clear"]);
    assert_eq!(work["github"]["state"], "waiting", "the request to send never asks GitHub");
    let regular = work["checks"].as_array().unwrap().iter().find(|c| c["id"] == "regular_input").unwrap();
    assert!(regular["evidence"][0]["start_ms"].is_i64() && !regular["honest"].as_str().unwrap().is_empty(), "{regular}");
    assert!(work["checks"].to_string().contains("(@eve)"));
    assert!(work["others"].as_array().unwrap().iter().any(|o| o["id"] == theirs && o["same_repo"] == true && o["username"] == "eve"));
    let levels: Vec<&str> = work["checks"].as_array().unwrap().iter().map(|c| c["level"].as_str().unwrap()).collect();
    assert!(levels.windows(2).all(|w| w[0] >= w[1]), "notices first: {levels:?}");
    let limited = gia.read(&base(id)).await;
    assert!(!limited["checks"].to_string().contains("@eve"), "only site reviewers are told whose");

    submissions::run::github_tick(&app.st).await.unwrap();
    let work = boss.read(&base(id)).await;
    assert_eq!(work["github"]["state"], "done", "{}", work["github"]);
    let repo = &work["github"]["repos"][0];
    assert_eq!((repo["fork_of"].as_str(), repo["readme"].as_bool(), repo["matched"].as_i64(), repo["missing"].as_i64()),
               (Some("them/template"), Some(true), Some(1), Some(1)), "{repo}");
    let found = ids(&work["checks"]);
    for check in ["repo_fork", "repo_older", "repo_missing"] {
        assert!(found.contains(&check), "{check} in {found:?}");
    }
    let states: Vec<&str> = work["commits"].as_array().unwrap().iter().map(|c| c["github"].as_str().unwrap()).collect();
    assert_eq!(states, ["missing", "match"]);

    let decision = json!({ "outcome": "changes", "reasons": ["other"], "message": "Tell us about the even input.",
                           "checks": ["regular_input", "copied_record", "repo_elsewhere"] });
    ok(&decide(&mut boss, id, decision).await);
    let res = ada.get(&format!("/api/app/submissions/{id}")).await;
    assert!(!res.body.contains("@eve") && !res.body.contains("\"eve\"") && !res.body.contains("repo_fork"), "{}", res.body);
    assert_eq!(ids(&ok(&res)["decision"]["checks"]), ["regular_input", "copied_record", "repo_elsewhere"]);
    let export = ada.get("/settings/export").await;
    let told = export.json()["submissions"].to_string();
    assert!(!told.contains("@eve") && !told.contains("\"eve\"") && !told.contains("\"who\""), "{told}");
    let cited = &export.json()["submissions"][0]["decisions"][0]["checks"];
    assert!(cited[2]["evidence"][0]["text"].is_string() && cited[2]["evidence"][0].get("program").is_none(), "{cited}");

    // A later submission with the same repository remembers the earlier one.
    app.exec(&format!("UPDATE submissions SET status = 'rejected' WHERE id = {id}")).await;
    let again = submit(&mut ada, "games", "ada/site", H).await;
    let found = boss.read(&base(again)).await;
    let found = ids(&found["checks"]);
    assert!(found.contains(&"repo_again") && found.contains(&"earlier_decision"), "{found:?}");

    // The program's own key lists its submissions and nothing kept from participants.
    let key = programs::new_key(&app.st.pool, None, "games", None, "test").await.unwrap().0;
    let res = app.api(Method::GET, "/api/v1/program/submissions", None, Some(&key)).await;
    let list = ok(&res);
    assert_eq!(list["submissions"].as_array().unwrap().len(), 3);
    for word in ["checks", "notes", "pictures", "reviewer", "boss"] {
        assert!(!res.body.contains(word), "{word}: {}", res.body);
    }
    let changed = app.api(Method::GET, "/api/v1/program/submissions?status=rejected", None, Some(&key)).await;
    assert_eq!(ok(&changed)["submissions"][0]["id"], id);
    let after = app.api(Method::GET, &format!("/api/v1/program/submissions?after_id={theirs}"), None, Some(&key)).await;
    let after: Vec<i64> = ok(&after)["submissions"].as_array().unwrap().iter().map(|s| s["id"].as_i64().unwrap()).collect();
    assert_eq!(after, [id, again]);
    let later = app.api(Method::GET, &format!("/api/v1/program/submissions?since_ms={}", (now() * 1000.0) as i64 + 60_000), None, Some(&key)).await;
    assert_eq!(ok(&later)["submissions"], json!([]));
    assert_eq!(app.api(Method::GET, "/api/v1/program/submissions", None, None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(app.api(Method::GET, "/api/v1/program/submissions", None, Some(&ada.token)).await.status, StatusCode::UNAUTHORIZED);
    assert!(ada.get("/api/app/activity").await.body.contains("GAMES read your submissions"));
    app.finish().await;
}

#[tokio::test]
async fn a_program_reviewer_is_shown_only_their_own_programs() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let mut boss = person(&app, "Boss", "admin").await;
    let mut ada = person(&app, "Ada", "user").await;
    let mut eve = person(&app, "Eve", "user").await;
    let mut gia = person(&app, "Gia", "user").await;
    program(&app, &mut boss, "games", true).await;
    program(&app, &mut boss, "tools", true).await;
    boss.write("/api/app/review/programs/games/reviewers", json!({ "username": "gia", "add": true })).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 3.0 * H).await;
    counted(&app, &eve, "ada/site", ago(2.0), ago(2.0) + 3.0 * H).await;
    submit(&mut eve, "tools", "ada/site", H).await;
    let earlier = submit(&mut ada, "tools", "ada/site", H).await;
    app.exec(&format!("UPDATE submissions SET status = 'rejected' WHERE id = {earlier}")).await;
    let id = submit(&mut ada, "games", "ada/site", H).await;
    let elsewhere = ["repo_elsewhere", "repo_again", "earlier_decision"];

    let all = boss.read(&base(id)).await;
    for check in elsewhere {
        assert!(ids(&all["checks"]).contains(&check), "{check} in {}", all["checks"]);
    }
    assert!(all["checks"].to_string().contains("(@eve)") && all["person"]["trust"].is_string());
    let theirs = gia.read(&base(id)).await;
    assert_eq!((&theirs["person"]["trust"], theirs["others"].as_array().unwrap().len()), (&Value::Null, 0));
    for check in elsewhere {
        assert!(!ids(&theirs["checks"]).contains(&check) && ids(&theirs["clear"]).contains(&check), "{check}");
    }
    for (who, work) in [(&mut boss, &all), (&mut gia, &theirs)] {
        let queue = who.read("/api/app/review/queue?program=games").await;
        let row = queue["rows"].as_array().unwrap().iter().find(|r| r["id"] == id).unwrap();
        for (level, count) in [("notice", "notices"), ("info", "infos")] {
            let shown = work["checks"].as_array().unwrap().iter().filter(|c| c["level"] == level).count();
            assert_eq!(row[count].as_u64(), Some(shown as u64), "{level}");
        }
    }
    let cite = json!({ "outcome": "changes", "reasons": ["unfinished"], "message": "m", "checks": ["repo_elsewhere"] });
    assert_eq!(decide(&mut gia, id, cite).await.status, StatusCode::BAD_REQUEST, "not one they were shown");

    // The same answer as when there is nothing elsewhere to find.
    app.exec(&format!("UPDATE submissions SET status = 'withdrawn' WHERE id <> {id}")).await;
    gia.write(&format!("{}/recheck", base(id)), json!({})).await;
    let nothing = gia.read(&base(id)).await;
    assert_eq!((&nothing["checks"], &nothing["clear"]), (&theirs["checks"], &theirs["clear"]));
    app.exec("UPDATE submissions SET status = 'waiting'").await;
    gia.write(&format!("{}/recheck", base(id)), json!({})).await;

    accounts::delete(&app.st.pool, eve.id).await.unwrap();
    assert!(boss.read(&base(id)).await["checks"].to_string().contains("(a deleted account)"));
    app.finish().await;
}

#[tokio::test]
async fn merges_later_work_arrived_commits_and_bans_are_read_rightly() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let mut boss = person(&app, "Boss", "admin").await;
    let mut ada = person(&app, "Ada", "user").await;
    let eve = person(&app, "Eve", "user").await;
    program(&app, &mut boss, "games", true).await;
    counted(&app, &ada, "ada/old", ago(3.0), ago(3.0) + 2.0 * H).await;
    commit(&app, &ada, "ada/old", "aaaa111", ago(3.0) + 60.0, 40).await;
    commit(&app, &eve, "ada/old", "aaaa111", ago(3.0) + 60.0, 40).await;
    app.exec(&format!("UPDATE commits SET via = 'arrived' WHERE user_id = {}", eve.id)).await;
    let id = submit(&mut ada, "games", "ada/old", H).await;
    app.exec(&format!(
        "INSERT INTO projects (user_id, id, first_seen, last_seen) VALUES ({id}, 'ada/new', 0, 0);
         INSERT INTO project_aliases (user_id, alias, canonical) VALUES ({id}, 'ada/old', 'ada/new')",
        id = ada.id
    ))
    .await;
    let recheck = format!("{}/recheck", base(id));
    boss.write(&recheck, json!({})).await;
    let work = boss.read(&base(id)).await;
    assert_eq!((&work["projects"], work["stretches"][0]["project"].as_str()), (&json!(["ada/new"]), Some("ada/new")));
    assert_eq!((work["counted_now_secs"].as_i64(), work["commits"].as_array().unwrap().len()), (Some(7200), 1));
    assert!(ids(&work["clear"]).contains(&"time_changed"), "{}", work["checks"]);
    assert!(ids(&work["clear"]).contains(&"shared_commits"), "a commit that only arrived there: {}", work["checks"]);

    // Work done after sending is not a change to what was sent; a late upload of earlier work is.
    app.exec(&format!("UPDATE submissions SET submitted_at = to_timestamp({})", ago(2.0))).await;
    counted(&app, &ada, "ada/new", ago(1.0), ago(1.0) + H).await;
    boss.write(&recheck, json!({})).await;
    assert!(ids(&boss.read(&base(id)).await["clear"]).contains(&"time_changed"));
    counted(&app, &ada, "ada/new", ago(3.0) + 5.0 * H, ago(3.0) + 6.0 * H).await;
    boss.write(&recheck, json!({})).await;
    assert!(ids(&boss.read(&base(id)).await["checks"]).contains(&"time_changed"));

    // A ban stops an approval, at either look.
    assert_eq!(ok(&decide(&mut boss, id, reject()).await)["status"], "second_look");
    let mut kim = person(&app, "Kim", "reviewer").await;
    ok(&second(&mut kim, id, false, "Look again.").await);
    assert_eq!(ok(&decide(&mut boss, id, approve()).await)["status"], "second_look");
    app.exec("UPDATE users SET trust = 'banned' WHERE username = 'ada'").await;
    let res = second(&mut kim, id, true, "").await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);
    ok(&second(&mut kim, id, false, "Banned since.").await);
    let res = decide(&mut boss, id, approve()).await;
    assert!(res.status == StatusCode::CONFLICT && res.body.contains("banned"), "{}", res.body);
    ok(&decide(&mut boss, id, reject()).await);
    app.finish().await;
}

#[tokio::test]
async fn repository_links_are_read_as_people_copy_them() {
    let api = fake_github().await;
    let app = TestApp::with(&[("PARALLAX_GITHUB_API", &api), ("PARALLAX_GITHUB_TOKEN", "ghp_synthetic")]).await;
    let _ = app.st.second_roll.set(|| 1);
    let mut boss = person(&app, "Boss", "admin").await;
    let mut ada = person(&app, "Ada", "user").await;
    program(&app, &mut boss, "games", true).await;
    let mut sent = Vec::new();
    for (day, project, link) in [
        (4.0, "team/site", "https://www.github.com/team/site/tree/main/"),
        (3.0, "ada/tool", "https://gitlab.com/ada/tool"),
        (2.0, "ada/other", "https://github.com/ada"),
    ] {
        counted(&app, &ada, project, ago(day), ago(day) + 2.0 * H).await;
        // These commits came from elsewhere, so they say nothing about who did the work.
        for sha in [SHA, "1111111111", "2222222222"] {
            commit(&app, &ada, project, sha, ago(day) + 60.0, 40).await;
        }
        let mut body = form("games", project, H);
        body["repo_url"] = json!(link);
        sent.push(ada.write("/api/app/submissions", body).await["id"].as_i64().unwrap());
    }
    app.exec("UPDATE commits SET via = 'arrived'").await;
    submissions::run::github_tick(&app.st).await.unwrap();

    let work = boss.read(&base(sent[0])).await;
    assert_eq!(work["github"]["repos"][0]["url"], "https://github.com/team/site");
    assert_eq!((work["github"]["repos"].as_array().unwrap().len(), work["github"]["repos"][0]["unseen"].as_i64()), (1, Some(3)));
    assert!(ids(&work["checks"]).contains(&"repo_other_people"), "{}", work["checks"]);

    // Asking again leaves the last answer in place until the next one.
    boss.write(&format!("{}/recheck", base(sent[0])), json!({})).await;
    let again = boss.read(&base(sent[0])).await;
    assert_eq!((again["github"]["state"].as_str(), &again["github"]["repos"]), (Some("waiting"), &work["github"]["repos"]));
    assert!(ids(&again["checks"]).contains(&"repo_other_people"), "{}", again["checks"]);

    let other = boss.read(&base(sent[1])).await;
    assert_eq!(other["github"]["state"], "done", "{}", other["github"]);
    assert_eq!(other["github"]["repos"][0]["error"], "not a GitHub link, so GitHub was not asked");
    assert!(!ids(&other["clear"]).iter().chain(&ids(&other["checks"])).any(|c| *c == "repo_unreadable"), "{other}");
    assert!(!ids(&other["clear"]).iter().any(|c| c.starts_with("repo_fork") || c.starts_with("repo_missing")), "{}", other["clear"]);

    let broken = boss.read(&base(sent[2])).await;
    assert_eq!(broken["github"]["state"], "done", "{}", broken["github"]);
    assert!(ids(&broken["checks"]).contains(&"repo_unreadable"), "{}", broken["checks"]);
    app.finish().await;
}

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn pictures_are_seen_only_through_a_submission_whose_dates_they_fall_in() {
    let folder = Folder(std::env::temp_dir().join(format!("parallax-submissions-test-{}-{}", std::process::id(), now())));
    let app = TestApp::with(&[("PARALLAX_PROOF_DIR", folder.0.to_str().unwrap())]).await;
    let _ = app.st.second_roll.set(|| 1);
    let mut boss = person(&app, "Boss", "admin").await;
    let mut ada = person(&app, "Ada", "user").await;
    let mut gia = person(&app, "Gia", "user").await;
    let mut tom = person(&app, "Tom", "user").await;
    program(&app, &mut boss, "games", true).await;
    program(&app, &mut boss, "tools", true).await;
    boss.write("/api/app/review/programs/games/reviewers", json!({ "username": "gia", "add": true })).await;
    boss.write("/api/app/review/programs/tools/reviewers", json!({ "username": "tom", "add": true })).await;
    let start = ago(3.0) + 8.0 * H;
    counted(&app, &ada, "ada/site", start, start + 2.0 * H).await;
    let id = submit(&mut ada, "games", "ada/site", H).await;

    let request = |at: f64, reason: &str| {
        format!(
            "INSERT INTO proof_requests (user_id, device_id, reason, day, start_ts, end_ts, due_ts, sent_at)
             SELECT user_id, id, '{reason}', '{}', {at}, {}, {}, now() FROM devices WHERE user_id = {} RETURNING id",
            date(at), at + 600.0, now() + DAY, ada.id
        )
    };
    let mut pictures = Vec::new();
    for (at, reason) in [(start, "random"), (ago(40.0), "overlap")] {
        let c = app.st.pool.get().await.unwrap();
        let request: i64 = c.query_one(&request(at, reason), &[]).await.unwrap().get(0);
        let at_ms = (at * 1000.0) as i64;
        std::fs::create_dir_all(folder.0.join(request.to_string())).unwrap();
        std::fs::write(folder.0.join(request.to_string()).join(at_ms.to_string()), b"\x89PNG\r\n\x1a\nx").unwrap();
        c.execute("INSERT INTO proof_pictures (request_id, at_ms, bytes, mime) VALUES ($1, $2, 9, 'image/png')", &[&request, &at_ms])
            .await
            .unwrap();
        pictures.push((request, format!("{}/pictures/{request}/{at_ms}", base(id))));
    }
    let (inside, outside) = (&pictures[0], &pictures[1]);

    let work = gia.read(&base(id)).await;
    assert_eq!(work["proof"]["requests"].as_array().unwrap().len(), 1, "{}", work["proof"]);
    let res = gia.get(&inside.1).await;
    assert_eq!((res.status, res.headers[header::CONTENT_TYPE].to_str().unwrap()), (StatusCode::OK, "image/png"), "{}", res.body);
    assert_eq!(gia.get(&outside.1).await.status, StatusCode::NOT_FOUND);
    assert_eq!(tom.get(&inside.1).await.status, StatusCode::NOT_FOUND);
    assert_eq!(ada.get(&inside.1).await.status, StatusCode::NOT_FOUND);
    assert_eq!(gia.get(&format!("/api/app/review/proof/{}/pictures/{}", inside.0, (start * 1000.0) as i64)).await.status, StatusCode::NOT_FOUND);

    let answer = |request: i64| format!("{}/proof/{request}", base(id));
    let not_ok = json!({ "decision": "not_ok", "note": "A film." });
    assert_eq!(tom.send(&answer(inside.0), not_ok.clone()).await.status, StatusCode::NOT_FOUND);
    assert_eq!(gia.send(&answer(outside.0), not_ok.clone()).await.status, StatusCode::NOT_FOUND);
    gia.write(&answer(inside.0), not_ok.clone()).await;
    assert!(ids(&gia.read(&base(id)).await["checks"]).contains(&"proof_not_ok"), "at once");
    let res = boss.send(&answer(inside.0), json!({ "decision": "ok" })).await;
    assert_eq!((res.status, res.json()["error"].as_str()), (StatusCode::CONFLICT, Some("This has already been answered.")));
    gia.write(&answer(inside.0), json!({ "decision": "ok" })).await;
    assert!(ids(&gia.read(&base(id)).await["clear"]).contains(&"proof_not_ok"), "their own answer can be changed");
    assert!(ada.get("/api/app/activity").await.body.contains("A staff member looked at pictures you sent"));

    ok(&decide(&mut boss, id, json!({ "outcome": "changes", "reasons": ["unfinished"], "message": "Finish it." })).await);
    let res = gia.send(&answer(inside.0), not_ok.clone()).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "decided: {}", res.body);
    ada.write(&format!("/api/app/submissions/{id}/withdraw"), json!({})).await;
    assert_eq!(gia.get(&inside.1).await.status, StatusCode::NOT_FOUND);
    assert_eq!(gia.send(&answer(inside.0), not_ok).await.status, StatusCode::CONFLICT);
    assert_eq!(gia.read(&base(id)).await["proof"]["requests"][0]["pictures"], json!([]));
    app.finish().await;
}

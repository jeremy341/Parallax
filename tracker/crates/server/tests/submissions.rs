//! Submissions from a program's key to a decision and back. All data here is made up.

mod common;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, HeaderMap, Request, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use common::review::*;
use common::TestApp;
use parallax_server::{accounts, submissions, util::now};
use serde_json::{json, Value};

fn never_told(body: &str) {
    for secret in ["second_look", "Rev", "@rev", "\"rev\"", "secret note", "second look", "Held", "Sent back", "history", "\"notes\"", "held"] {
        assert!(!body.contains(secret), "someone outside the team is told {secret}: {body}");
    }
}

#[tokio::test]
async fn a_submission_goes_from_the_key_to_a_decision_an_appeal_and_its_answer() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let mut ada = person(&app, "Ada").await;
    let mut rev = person(&app, "Rev").await;
    let mut kim = person(&app, "Kim").await;
    let games = program(&app, "games").await;
    member(&app, &games, &rev, "lead").await;
    member(&app, &games, &kim, "final").await;
    connect(&app, &games, &ada, ALL).await;
    counted(&app, &ada, "ada/site", ago(3.0) + 10.0 * H, ago(3.0) + 13.0 * H).await;
    assert_eq!(ada.read("/api/app/me").await["reviews"], false);
    assert_eq!(rev.read("/api/app/me").await["reviews"], true);

    let res = api(&app, &games, INTAKE, Some(sent("ada", "sg-1", "ada/site", 2.0 * H))).await;
    assert_eq!((res.status, res.headers[header::CACHE_CONTROL].to_str().unwrap()), (StatusCode::CREATED, "no-store"), "{}", res.body);
    let out = res.json();
    let id = out["id"].as_i64().unwrap();
    assert_eq!((out["status"].as_str(), out["counted_secs"].as_i64(), out["claimed_secs"].as_i64(), out["round"].as_i64()),
               (Some("waiting"), Some(10800), Some(7200), Some(1)));
    assert_eq!((&out["participant"], &out["external_id"], &out["decision"], &out["appeal"]),
               (&json!({ "id": ada.id, "username": "ada" }), &json!("sg-1"), &Value::Null, &Value::Null));
    assert_eq!(out["review_url"], format!("{}/review/games/s/{id}", app.st.config.public_url));

    let queue = rev.read("/api/programs/games/queue").await;
    assert_eq!((queue["counts"]["waiting"].as_i64(), queue["rows"][0]["username"].as_str()), (Some(1), Some("ada")));
    assert_eq!((&queue["rows"][0]["external_id"], &queue["rows"][0]["connected"]), (&json!("sg-1"), &json!(true)));
    assert!(queue["oldest_ms"].as_i64().unwrap() > 0);
    for (q, found) in [("sg-1", 1), ("A%20si", 1), ("ada", 1), ("%25", 0), ("nothing", 0)] {
        let rows = rev.read(&format!("/api/programs/games/queue?q={q}")).await;
        assert_eq!(rows["rows"].as_array().unwrap().len(), found, "{q}");
    }
    assert_eq!(rev.write("/api/programs/games/next", json!({})).await["id"], id);
    assert_eq!(rev.read("/api/programs/games/queue?show=mine").await["rows"][0]["claim"]["mine"], true);

    let at = base(&games, id);
    rev.write(&format!("{at}/notes"), json!({ "body": "secret note" })).await;
    let work = rev.read(&at).await;
    assert_eq!((&work["program"], work["person"]["username"].as_str()), (&json!({ "slug": "games", "name": "GAMES" }), Some("ada")));
    assert_eq!((work["person"]["computers"].as_i64(), work["person"]["timezone"].as_str()), (Some(1), Some("UTC")));
    assert!(work["person"].get("trust").is_none(), "the site's trust level is not the program's");
    assert_eq!((work["counted_now_secs"].as_i64(), work["kinds"][0]["secs"].as_i64(), work["days"][0]["secs"].as_i64()),
               (Some(10800), Some(10800), Some(10800)));
    assert_eq!(work["can"], json!({ "claim": true, "decide": true, "second": false, "reopen": false, "hold": true, "unhold": false,
        "fraud_ask": true, "fraud_score": true, "ban_propose": true, "ban_decide": false, "ban_drop": false }));
    assert_eq!(work["github"], json!({ "state": "off", "repos": [] }));
    assert!(ids(&work["checks"]).contains(&"blind_device"), "{}", work["checks"]);
    assert!(ids(&work["clear"]).contains(&"copied_record"), "{}", work["clear"]);
    assert_eq!(work["notes"][0]["by"], "rev");

    let start = work["start_ms"].as_i64().unwrap();
    let cut = json!({ "start_ms": work["stretches"][0]["start_ms"], "end_ms": work["stretches"][0]["start_ms"].as_i64().unwrap() + 7_200_000,
                      "reason": "other_work" });
    for (bad, why) in [
        (json!({ "outcome": "approved", "approved_secs": 7202 }), "more than claimed"),
        (json!({ "outcome": "approved", "cuts": [cut], "approved_secs": 3602, "reasons": ["other_work"], "message": "m" }), "more than left"),
        (json!({ "outcome": "approved", "approved_secs": 3600, "message": "m" }), "fewer without a reason"),
        (json!({ "outcome": "approved", "approved_secs": 3600, "reasons": ["other_work"] }), "fewer without a message"),
        (json!({ "outcome": "approved", "reasons": ["other_work"] }), "a reason for a full approval"),
        (json!({ "outcome": "changes", "reasons": ["not_own_work"], "message": "m" }), "a reason of another outcome"),
        (json!({ "outcome": "rejected", "reasons": ["not_own_work"] }), "no message"),
        (json!({ "outcome": "approved", "cuts": [{ "start_ms": start - 1, "end_ms": start + 1000, "reason": "other_work" }] }), "outside the dates"),
        (json!({ "outcome": "approved", "checks": ["copied_record"] }), "a check that did not fire"),
        (json!({ "outcome": "maybe" }), "no such outcome"),
    ] {
        let res = decide(&mut rev, &games, id, bad).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{why}: {}", res.body);
    }
    let decision = json!({ "outcome": "approved", "cuts": [cut], "reasons": ["other_work"], "checks": ["blind_device"],
                           "message": "An hour of this was fine.", "note": "secret note" });
    assert_eq!(ok(&decide(&mut rev, &games, id, decision).await)["status"], "approved");

    let res = api(&app, &games, &format!("{INTAKE}/{id}"), None).await;
    never_told(&res.body);
    let out = ok(&res);
    assert_eq!((out["status"].as_str(), out["approved_secs"].as_i64()), (Some("approved"), Some(3600)));
    assert_eq!(out["decision"]["reasons"], json!([{ "code": "other_work", "text": "Some time was on other work" }]));
    assert_eq!(out["decision"]["cuts"][0]["text"], "Some time was on other work");
    assert_eq!(ids(&out["decision"]["checks"]), ["blind_device"]);
    assert!(out["decision"]["checks"][0].get("evidence").is_none(), "{out}");
    assert!(out["appeal_until_ms"].as_i64().unwrap() > out["decision"]["at_ms"].as_i64().unwrap());

    let res = ada.get("/api/app/apps/reviews").await;
    never_told(&res.body);
    let mine = ok(&res);
    assert_eq!((&mine["reviews"][0]["program"], &mine["reviews"][0]["approved_secs"]), (&json!("GAMES"), &json!(3600)));
    assert_eq!(mine["reviews"][0]["decision"]["message"], "An hour of this was fine.");
    let activity = ada.get("/api/app/activity").await.body;
    for line in ["GAMES sent one of your projects for review", "A reviewer of GAMES looked at one of your submissions",
                 "A reviewer of GAMES answered one of your submissions"] {
        assert!(activity.contains(line), "{line}: {activity}");
    }
    assert!(!activity.contains("rev\""), "{activity}");
    assert_eq!(app.count("SELECT count(*) FROM audit_log WHERE action = 'submission.view' AND target_user_id = $1", ada.id).await, 1);
    // The decision keeps its copy of everything it was made on, and the hours left out as other work are free again.
    assert_eq!(app.count("SELECT jsonb_array_length(based_on->'stretches')::bigint FROM submission_decisions WHERE submission_id = $1", id).await, 1);
    let other = submit(&app, &games, &ada, "sg-2", "ada/site", 2.0 * H).await;
    assert_eq!(rev.read(&at).await["counted_now_secs"], 10800);
    ok(&api(&app, &games, &format!("{INTAKE}/{other}/withdraw"), Some(json!({}))).await);

    let appeal = format!("{INTAKE}/{id}/appeal");
    let out = ok(&api(&app, &games, &appeal, Some(json!({ "text": "The two hours were this project." }))).await);
    assert_eq!((&out["appeal"]["text"], &out["appeal"]["answered_ms"], &out["appeal_until_ms"]),
               (&json!("The two hours were this project."), &Value::Null, &Value::Null));
    let again = api(&app, &games, &appeal, Some(json!({ "text": "Again." }))).await;
    assert_eq!((again.status, again.json()["code"].as_str()), (StatusCode::CONFLICT, Some("decided")), "{}", again.body);
    let queue = kim.read("/api/programs/games/queue?show=appeal").await;
    assert_eq!((queue["counts"]["appeal"].as_i64(), queue["rows"][0]["appeal"].as_bool()), (Some(1), Some(true)));
    assert_eq!(rev.write("/api/programs/games/next", json!({ "show": "appeal" })).await["id"], Value::Null, "not their own decision");
    let res = decide(&mut rev, &games, id, approve()).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN, "{}", res.body);
    assert_eq!(kim.write("/api/programs/games/next", json!({ "show": "appeal" })).await["id"], id);
    assert_eq!(kim.read(&at).await["appeal"]["text"], "The two hours were this project.");
    assert_eq!(ok(&decide(&mut kim, &games, id, approve()).await)["status"], "approved");
    let out = ok(&api(&app, &games, &format!("{INTAKE}/{id}"), None).await);
    assert_eq!((out["approved_secs"].as_i64(), &out["appeal_until_ms"]), (Some(7200), &Value::Null));
    assert!(out["appeal"]["answered_ms"].is_i64(), "{out}");
    assert!(ada.get("/api/app/activity").await.body.contains("GAMES sent your appeal"));

    let export = ada.get("/settings/export").await;
    assert_eq!(export.status, StatusCode::OK);
    never_told(export.body.split("\"submissions\":").nth(1).unwrap().split("\"events\":").next().unwrap());
    let export = export.json();
    assert_eq!(export["submissions"][0]["approved_secs"], 7200);
    assert_eq!(export["submissions"][0]["decisions"].as_array().unwrap().len(), 2);
    assert_eq!(export["submissions"][0]["appeals"][0]["text"], "The two hours were this project.");

    accounts::delete(&app.st.pool, ada.id).await.unwrap();
    assert_eq!(api(&app, &games, &format!("{INTAKE}/{id}"), None).await.status, StatusCode::NOT_FOUND);
    app.finish().await;
}

#[tokio::test]
async fn intake_names_nobody_who_did_not_allow_it_and_checks_what_is_sent() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    let eve = person(&app, "Eve").await;
    let gia = person(&app, "Gia").await;
    let games = program(&app, "games").await;
    connect(&app, &games, &ada, ALL).await;
    connect(&app, &games, &eve, "{profile,read}").await;
    app.exec(&format!("UPDATE users SET slack_id = 'U0ADA' WHERE id = {}; UPDATE users SET slack_id = 'U0GIA' WHERE id = {}", ada.id, gia.id)).await;
    counted(&app, &ada, "ada/site", ago(30.0), ago(30.0) + 2.0 * H).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 2.0 * H).await;
    counted(&app, &ada, "ada/secret", ago(4.0), ago(4.0) + 2.0 * H).await;
    app.exec(&format!("UPDATE projects SET hidden = TRUE WHERE user_id = {} AND id = 'ada/secret'", ada.id)).await;

    // Unknown, unconnected and connected without `review` cannot be told apart.
    let mut refusals = Vec::new();
    for who in ["nobody", "999999", "gia", "U0GIA", &gia.id.to_string(), "eve", &eve.id.to_string()] {
        let res = api(&app, &games, INTAKE, Some(sent(who, "x-1", "ada/site", H))).await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{who}: {}", res.body);
        refusals.push(res.body);
    }
    refusals.dedup();
    assert_eq!(refusals.len(), 1, "{refusals:?}");
    assert!(refusals[0].contains("\"not_connected\""));

    let with = |field: &str, value: Value| {
        let mut body = sent("ada", "bad-1", "ada/site", H);
        body[field] = value;
        body
    };
    for (body, why) in [
        (with("external_id", json!("")), "no id"),
        (with("external_id", json!("x".repeat(101))), "long id"),
        (with("title", json!("")), "no title"),
        (with("title", json!("x".repeat(121))), "long title"),
        (with("description", json!("x".repeat(4001))), "long description"),
        (with("repo_url", json!("javascript:alert(1)")), "not a web address"),
        (with("demo_url", json!("https://user:pw@example.test/")), "credentials"),
        (with("demo_url", json!(format!("https://example.test/{}", "a".repeat(500)))), "long address"),
        (with("projects", json!([])), "no projects"),
        (with("projects", json!((0..21).map(|n| format!("p{n}")).collect::<Vec<_>>())), "too many"),
        (with("projects", json!(["eve/secret"])), "not their project"),
        (with("projects", json!(["ada/secret"])), "a hidden project"),
        (with("from", json!(date(ago(100.0)))), "more than 92 days"),
        (with("to", json!(date(ago(20.0)))), "backwards"),
        (with("claimed_secs", json!(59)), "under a minute"),
        (with("claimed_secs", json!("lots")), "wrong type"),
        (with("participant", json!(null)), "no participant"),
    ] {
        let res = api(&app, &games, INTAKE, Some(body)).await;
        assert_eq!((res.status, res.json()["code"].as_str()), (StatusCode::BAD_REQUEST, Some("invalid")), "{why}: {}", res.body);
    }
    let hidden = api(&app, &games, INTAKE, Some(with("projects", json!(["ada/secret"])))).await;
    let unknown = api(&app, &games, INTAKE, Some(with("projects", json!(["ada/nothing"])))).await;
    assert_eq!(hidden.body, unknown.body);

    let res = api(&app, &games, INTAKE, Some(with("claimed_secs", json!(7201)))).await;
    assert_eq!((res.status, res.json()["code"].as_str(), res.json()["available_secs"].as_i64()),
               (StatusCode::UNPROCESSABLE_ENTITY, Some("no_time"), Some(7200)), "{}", res.body);

    let header = app.api(axum::http::Method::GET, &format!("{INTAKE}?api_key={}", games.key), None, None).await;
    assert_eq!(header.status, StatusCode::UNAUTHORIZED, "the key goes in the header only");
    for token in [None, Some(ada.token.as_str()), Some("kp_wrong")] {
        let res = app.api(axum::http::Method::POST, INTAKE, Some(sent("ada", "x", "ada/site", H)), token).await;
        assert_eq!((res.status, res.json()["code"].as_str()), (StatusCode::UNAUTHORIZED, Some("unauthorized")), "{}", res.body);
    }
    assert_eq!(app.count("SELECT count(*) FROM submissions WHERE user_id = $1", ada.id).await, 0);

    // A Slack ID, the account id as a number, and no claim: everything that is free.
    let mut body = sent("U0ADA", "s-1", "ada/site", H);
    body.as_object_mut().unwrap().remove("claimed_secs");
    let out = ok(&api(&app, &games, INTAKE, Some(body)).await);
    assert_eq!((out["claimed_secs"].as_i64(), out["participant"]["id"].as_i64()), (Some(7200), Some(ada.id)));
    ok(&api(&app, &games, &format!("{INTAKE}/{}/withdraw", out["id"]), Some(json!({}))).await);
    let mut body = sent("ada", "s-2", "ada/site", 60.0);
    body["participant"] = json!(ada.id);
    ok(&api(&app, &games, INTAKE, Some(body)).await);

    // A hundred waiting for one participant at most.
    app.exec(
        "INSERT INTO submissions (user_id, program_id, external_id, content_hash, title, description, repo_url, repo_key, demo_url,
             projects, tz, from_day, to_day, start_ts, end_ts, claimed_secs, counted_secs, agent_secs, stretches, github_state)
         SELECT user_id, program_id, 'copy-' || n, content_hash, title, description, repo_url, repo_key, demo_url, projects, tz,
             from_day, to_day, start_ts, end_ts, claimed_secs, counted_secs, agent_secs, '[]', github_state
         FROM submissions, generate_series(1, 99) n WHERE external_id = 's-2'",
    )
    .await;
    let res = api(&app, &games, INTAKE, Some(sent("ada", "s-101", "ada/site", 60.0))).await;
    assert_eq!((res.status, res.json()["code"].as_str()), (StatusCode::CONFLICT, Some("busy")), "{}", res.body);

    app.exec(&format!("UPDATE users SET trust = 'banned' WHERE id = {}", ada.id)).await;
    let res = api(&app, &games, INTAKE, Some(sent("ada", "s-102", "ada/site", 60.0))).await;
    assert_eq!(res.json()["code"], "not_connected", "{}", res.body);
    app.finish().await;
}

#[tokio::test]
async fn the_same_external_id_repeats_waits_or_starts_a_new_round() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let ada = person(&app, "Ada").await;
    let eve = person(&app, "Eve").await;
    let mut boss = person(&app, "Boss").await;
    let games = program(&app, "games").await;
    member(&app, &games, &boss, "lead").await;
    connect(&app, &games, &ada, ALL).await;
    connect(&app, &games, &eve, ALL).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 2.0 * H).await;
    let body = sent("ada", "g-1", "ada/site", H);
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;

    let res = api(&app, &games, INTAKE, Some(body.clone())).await;
    assert_eq!((res.status, res.json()["id"].as_i64(), res.json()["round"].as_i64()), (StatusCode::OK, Some(id), Some(1)), "{}", res.body);
    assert_eq!(app.count("SELECT count(*) FROM submission_events WHERE submission_id = $1", id).await, 1, "nothing new");
    let res = api(&app, &games, INTAKE, Some(sent("ada", "g-1", "ada/site", 2.0 * H))).await;
    assert_eq!((res.status, res.json()["code"].as_str()), (StatusCode::CONFLICT, Some("busy")), "{}", res.body);
    let res = api(&app, &games, INTAKE, Some(sent("eve", "g-1", "ada/site", H))).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.body);

    let changes = json!({ "outcome": "changes", "reasons": ["readme_missing"], "message": "Add a README." });
    assert_eq!(ok(&decide(&mut boss, &games, id, changes).await)["status"], "changes");
    let res = api(&app, &games, INTAKE, Some(sent("ada", "g-1", "ada/site", 2.0 * H))).await;
    let out = res.json();
    assert_eq!((res.status, out["id"].as_i64(), out["round"].as_i64(), out["claimed_secs"].as_i64(), &out["decision"]),
               (StatusCode::CREATED, Some(id), Some(2), Some(7200), &Value::Null), "{}", res.body);

    // Taking back twice is the same answer, and it can be sent again after.
    let withdraw = format!("{INTAKE}/{id}/withdraw");
    for _ in 0..2 {
        assert_eq!(ok(&api(&app, &games, &withdraw, Some(json!({}))).await)["status"], "withdrawn");
    }
    assert_eq!(ok(&api(&app, &games, INTAKE, Some(body.clone())).await)["round"], 3);
    assert_eq!(ok(&decide(&mut boss, &games, id, approve()).await)["status"], "approved");
    for path in [INTAKE.to_string(), withdraw] {
        let res = api(&app, &games, &path, Some(if path == INTAKE { body.clone() } else { json!({}) })).await;
        assert_eq!((res.status, res.json()["code"].as_str()), (StatusCode::CONFLICT, Some("decided")), "{}", res.body);
    }

    // The list, by status, by id, by time and by the program's own id.
    let list = |q: String| {
        let (app, games) = (&app, &games);
        async move {
            let out = ok(&api(app, games, &format!("{INTAKE}{q}"), None).await);
            out["submissions"].as_array().unwrap().iter().map(|s| s["id"].as_i64().unwrap()).collect::<Vec<_>>()
        }
    };
    assert_eq!(list(String::new()).await, [id]);
    assert_eq!(list("?status=approved&external_id=g-1".into()).await, [id]);
    assert_eq!(list("?status=waiting".into()).await, [0i64; 0]);
    assert_eq!(list(format!("?after_id={id}")).await, [0i64; 0]);
    assert_eq!(list(format!("?since_ms={}", (now() * 1000.0) as i64 + 60_000)).await, [0i64; 0]);
    assert_eq!(list("?since_ms=0".into()).await, [id]);
    assert_eq!(api(&app, &games, &format!("{INTAKE}?status=held"), None).await.status, StatusCode::BAD_REQUEST);
    assert!(person(&app, "Ian").await.get("/api/app/activity").await.body.len() > 2);
    assert_eq!(app.count("SELECT count(*) FROM audit_log WHERE action = 'program.read' AND target_user_id = $1", ada.id).await, 1);
    app.finish().await;
}

#[tokio::test]
async fn twenty_sends_at_once_make_one_submission_and_one_stretch_goes_into_one() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    let games = program(&app, "games").await;
    let tools = program(&app, "tools").await;
    connect(&app, &games, &ada, ALL).await;
    connect(&app, &tools, &ada, ALL).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 2.0 * H).await;

    let body = sent("ada", "g-1", "ada/site", H);
    let mut sends = tokio::task::JoinSet::new();
    for _ in 0..20 {
        let request = Request::post(INTAKE)
            .header(header::AUTHORIZATION, format!("Bearer {}", games.key))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let router = app.router.clone();
        sends.spawn(async move { tower::ServiceExt::oneshot(router, request).await.unwrap().status() });
    }
    let mut statuses = sends.join_all().await;
    statuses.sort();
    assert_eq!(statuses.iter().filter(|s| **s == StatusCode::CREATED).count(), 1, "{statuses:?}");
    assert_eq!(statuses.iter().filter(|s| **s == StatusCode::OK).count(), 19, "{statuses:?}");
    assert_eq!(app.count("SELECT count(*) FROM submissions WHERE user_id = $1", ada.id).await, 1);
    assert_eq!(app.count("SELECT count(*) FROM submission_events e JOIN submissions s ON s.id = e.submission_id WHERE s.user_id = $1", ada.id).await, 1);

    // Two at once for all of the time: one of them gets it.
    counted(&app, &ada, "ada/tool", ago(2.0), ago(2.0) + H).await;
    let (a, b) = tokio::join!(
        api(&app, &games, INTAKE, Some(sent("ada", "a", "ada/tool", H))),
        api(&app, &games, INTAKE, Some(sent("ada", "b", "ada/tool", H)))
    );
    let mut statuses = [a.status, b.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::CREATED, StatusCode::UNPROCESSABLE_ENTITY], "{} {}", a.body, b.body);
    // What one program holds is nothing to another.
    let out = ok(&api(&app, &tools, INTAKE, Some(sent("ada", "g-1", "ada/tool", H))).await);
    assert_eq!(out["counted_secs"], 3600);
    app.finish().await;
}

#[tokio::test]
async fn without_the_connection_the_evidence_is_closed_and_nothing_can_be_approved() {
    let folder = Folder(std::env::temp_dir().join(format!("parallax-review-closed-{}-{}", std::process::id(), now())));
    let app = TestApp::with(&[("PARALLAX_PROOF_DIR", folder.0.to_str().unwrap())]).await;
    let _ = app.st.second_roll.set(|| 1);
    let mut ada = person(&app, "Ada").await;
    let mut boss = person(&app, "Boss").await;
    let games = program(&app, "games").await;
    member(&app, &games, &boss, "lead").await;
    // Somebody else who could give a second look: without one nothing is held for it.
    member(&app, &games, &person(&app, "Kim").await, "final").await;
    connect(&app, &games, &ada, ALL).await;
    let start = ago(3.0) + 8.0 * H;
    counted(&app, &ada, "ada/site", start, start + 2.0 * H).await;
    commit(&app, &ada, "ada/site", "aaaa111", start + 60.0, 40).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let picture = picture(&app, &folder, &ada, start, "random").await;
    let at = base(&games, id);
    let open = boss.read(&at).await;
    assert!(open["connected"] == true && !open["stretches"].as_array().unwrap().is_empty());
    assert_eq!(boss.get(&format!("{at}/pictures/{}/{}", picture.0, picture.1)).await.status, StatusCode::OK);
    let version = open["version"].clone();

    disconnect(&app, &games, &ada).await;
    let closed = boss.read(&at).await;
    assert_eq!(closed["connected"], false);
    for field in ["days", "kinds", "stretches", "commits", "checks", "clear", "others"] {
        assert_eq!(closed[field], json!([]), "{field}");
    }
    assert_eq!(closed["proof"]["requests"], json!([]));
    assert_eq!(closed["github"]["repos"], json!([]));
    assert_eq!((&closed["person"]["computers"], &closed["person"]["joined_ms"], &closed["person"]["timezone"]),
               (&Value::Null, &Value::Null, &Value::Null));
    assert_eq!((&closed["counted_secs"], &closed["counted_now_secs"], &closed["title"]), (&json!(7200), &json!(7200), &json!("A site")));
    let row = boss.read("/api/programs/games/queue").await["rows"][0].clone();
    assert_eq!((&row["connected"], &row["notices"], &row["infos"]), (&json!(false), &json!(0), &json!(0)));
    assert_eq!(boss.get(&format!("{at}/pictures/{}/{}", picture.0, picture.1)).await.status, StatusCode::NOT_FOUND);
    let res = boss.send(&format!("{at}/proof/{}", picture.0), json!({ "decision": "ok" })).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.body);
    assert_eq!(boss.send(&format!("{at}/recheck"), json!({})).await.status, StatusCode::CONFLICT);
    let res = boss.send(&format!("{at}/decision"), json!({ "outcome": "approved", "version": version })).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);
    let res = api(&app, &games, INTAKE, Some(sent("ada", "g-2", "ada/site", H))).await;
    assert_eq!(res.json()["code"], "not_connected");
    assert_eq!(ok(&api(&app, &games, &format!("{INTAKE}/{id}"), None).await)["counted_secs"], 7200, "what was sent stays");

    let rejected = json!({ "outcome": "rejected", "reasons": ["outside_rules"], "message": "No.", "version": version });
    assert_eq!(ok(&boss.send(&format!("{at}/decision"), rejected).await)["status"], "second_look");
    reconnect(&app, &games, &ada).await;
    assert!(!boss.read(&at).await["stretches"].as_array().unwrap().is_empty());
    disconnect(&app, &games, &ada).await;
    app.exec("UPDATE submissions SET status = 'rejected'; UPDATE submission_decisions SET state = 'final'").await;
    let res = api(&app, &games, &format!("{INTAKE}/{id}/appeal"), Some(json!({ "text": "Please." }))).await;
    assert_eq!((res.status, res.json()["code"].as_str()), (StatusCode::FORBIDDEN, Some("not_connected")), "{}", res.body);
    assert_eq!(ada.read("/api/app/apps/reviews").await["reviews"][0]["status"], "rejected");
    app.finish().await;
}

#[tokio::test]
async fn an_appeal_goes_to_someone_with_no_part_in_any_decision_of_the_round() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let ada = person(&app, "Ada").await;
    let mut rev = person(&app, "Rev").await;
    let mut kim = person(&app, "Kim").await;
    let mut lee = person(&app, "Lee").await;
    let mut sam = person(&app, "Sam").await;
    let mut joe = person(&app, "Joe").await;
    let games = program(&app, "games").await;
    member(&app, &games, &lee, "lead").await;
    member(&app, &games, &kim, "final").await;
    for p in [&rev, &sam, &joe] {
        member(&app, &games, p, "reviewer").await;
    }
    connect(&app, &games, &ada, ALL).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 3.0 * H).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let at = base(&games, id);

    // Rev's decision is sent back, and Lee's is reopened.
    ok(&decide(&mut rev, &games, id, reject()).await);
    ok(&second(&mut kim, &games, id, false, "Look again.").await);
    ok(&decide(&mut lee, &games, id, reject()).await);
    ok(&second(&mut kim, &games, id, true, "").await);
    let reopen = format!("{at}/reopen");
    assert_eq!(rev.send(&reopen, json!({ "reason": "x" })).await.status, StatusCode::FORBIDDEN);
    assert_eq!(lee.send(&reopen, json!({ "reason": "" })).await.status, StatusCode::BAD_REQUEST);
    lee.write(&reopen, json!({ "reason": "Decided by mistake." })).await;
    let out = ok(&api(&app, &games, &format!("{INTAKE}/{id}"), None).await);
    assert_eq!((out["status"].as_str(), &out["decision"], &out["approved_secs"]), (Some("waiting"), &Value::Null, &Value::Null));
    ok(&decide(&mut sam, &games, id, reject()).await);
    ok(&second(&mut kim, &games, id, true, "").await);
    ok(&api(&app, &games, &format!("{INTAKE}/{id}/appeal"), Some(json!({ "text": "It is a game." }))).await);

    for p in [&mut rev, &mut kim, &mut lee, &mut sam] {
        assert_eq!(p.write("/api/programs/games/next", json!({ "show": "appeal" })).await["id"], Value::Null, "{}", p.username);
        let can = p.read(&at).await["can"].clone();
        assert_eq!((&can["claim"], &can["decide"]), (&json!(false), &json!(false)), "{}", p.username);
        assert_eq!(p.send(&format!("{at}/claim"), json!({})).await.status, StatusCode::CONFLICT, "{}", p.username);
        assert_eq!(decide(p, &games, id, approve()).await.status, StatusCode::FORBIDDEN, "{}", p.username);
    }
    assert_eq!(joe.write("/api/programs/games/next", json!({ "show": "appeal" })).await["id"], id);
    assert_eq!(ok(&decide(&mut joe, &games, id, approve()).await)["status"], "approved");
    app.finish().await;
}

#[tokio::test]
async fn work_and_picture_requests_after_sending_are_not_looked_at() {
    let folder = Folder(std::env::temp_dir().join(format!("parallax-review-sent-{}-{}", std::process::id(), now())));
    let app = TestApp::with(&[("PARALLAX_PROOF_DIR", folder.0.to_str().unwrap())]).await;
    let ada = person(&app, "Ada").await;
    let mut boss = person(&app, "Boss").await;
    let games = program(&app, "games").await;
    member(&app, &games, &boss, "lead").await;
    connect(&app, &games, &ada, ALL).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 2.0 * H).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let sent_at = ago(2.0);
    app.exec(&format!("UPDATE submissions SET submitted_at = to_timestamp({sent_at})")).await;
    // A long day and a large commit, both inside the dates and after sending.
    for hour in 0..13 {
        let from = ago(1.0) + hour as f64 * H;
        counted(&app, &ada, "ada/site", from, from + H).await;
    }
    commit(&app, &ada, "ada/site", "eeee555", ago(1.0) + 60.0, 9000).await;
    let inside = picture(&app, &folder, &ada, ago(3.0), "random").await;
    let later = picture(&app, &folder, &ada, ago(1.0), "overlap").await;
    // Inside the dates, but not about a minute the submission counted.
    picture(&app, &folder, &ada, ago(3.0) + 5.0 * H, "no_output").await;

    let at = base(&games, id);
    boss.write(&format!("{at}/recheck"), json!({})).await;
    let work = boss.read(&at).await;
    for check in ["long_day", "large_commit"] {
        assert!(!ids(&work["checks"]).contains(&check), "{check} in {}", work["checks"]);
    }
    assert_eq!(work["commits"], json!([]));
    let shown: Vec<i64> = work["proof"]["requests"].as_array().unwrap().iter().map(|r| r["id"].as_i64().unwrap()).collect();
    assert_eq!(shown, [inside.0]);
    assert_eq!(boss.get(&format!("{at}/pictures/{}/{}", later.0, later.1)).await.status, StatusCode::NOT_FOUND);
    let res = boss.send(&format!("{at}/proof/{}", later.0), json!({ "decision": "ok" })).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.body);
    app.finish().await;
}

#[tokio::test]
async fn a_program_sets_what_is_looked_at_twice_and_which_checks_run() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 0);
    let ada = person(&app, "Ada").await;
    let mut boss = person(&app, "Boss").await;
    let games = program(&app, "games").await;
    member(&app, &games, &boss, "lead").await;
    // Somebody else who could give a second look: without one nothing is held for it.
    member(&app, &games, &person(&app, "Kim").await, "final").await;
    connect(&app, &games, &ada, ALL).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 5.0 * H).await;
    let settings = |boss_hours: i32, one_in: i32, on: bool, off: &[&str]| {
        json!({ "name": "GAMES", "about": "", "second_look": on, "second_look_hours": boss_hours, "second_look_one_in": one_in,
                "appeal_days": 30, "checks_off": off, "replies": [{ "name": "Readme", "text": "Add a README." }] })
    };
    let mut n = 0;
    let mut next = || {
        n += 1;
        format!("g-{n}")
    };
    for (hours, one_in, on, expected) in [(40, 10, true, "second_look"), (40, 0, true, "approved"), (1, 0, true, "second_look"), (1, 10, false, "approved")] {
        boss.write("/api/programs/games/settings", settings(hours, one_in, on, &[])).await;
        let id = submit(&app, &games, &ada, &next(), "ada/site", H).await;
        let status = ok(&decide(&mut boss, &games, id, approve()).await)["status"].clone();
        assert_eq!(status, expected, "hours {hours}, one in {one_in}, on {on}");
        app.exec("UPDATE submissions SET stretches = '[]', status = 'withdrawn'").await;
    }
    boss.write("/api/programs/games/settings", settings(40, 0, true, &["blind_device", "copied_record"])).await;
    let id = submit(&app, &games, &ada, &next(), "ada/site", H).await;
    let work = boss.read(&base(&games, id)).await;
    for check in ["blind_device", "copied_record"] {
        assert!(!ids(&work["checks"]).contains(&check) && !ids(&work["clear"]).contains(&check), "{work}");
    }
    assert_eq!(work["replies"], json!([{ "name": "Readme", "text": "Add a README." }]));
    let cite = json!({ "outcome": "changes", "reasons": ["other"], "message": "m", "checks": ["blind_device"] });
    assert_eq!(decide(&mut boss, &games, id, cite).await.status, StatusCode::BAD_REQUEST);
    app.finish().await;
}

#[tokio::test]
async fn claims_and_versions_keep_two_reviewers_from_judging_the_same_page() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let ada = person(&app, "Ada").await;
    let mut rev = person(&app, "Rev").await;
    let mut kim = person(&app, "Kim").await;
    let games = program(&app, "games").await;
    member(&app, &games, &rev, "reviewer").await;
    member(&app, &games, &kim, "final").await;
    connect(&app, &games, &ada, ALL).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 3.0 * H).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let at = base(&games, id);
    let claim = format!("{at}/claim");

    let first = rev.write(&claim, json!({})).await;
    assert_eq!((first["claim"]["by"].as_str(), first["claim"]["mine"].as_bool()), (Some("rev"), Some(true)));
    rev.write(&claim, json!({})).await;
    let res = kim.send(&claim, json!({})).await;
    assert_eq!((res.status, res.json()["by"].as_str()), (StatusCode::CONFLICT, Some("rev")), "{}", res.body);
    assert_eq!(kim.write("/api/programs/games/next", json!({})).await["id"], Value::Null);
    let res = decide(&mut kim, &games, id, approve()).await;
    assert_eq!((res.status, res.json()["by"].as_str()), (StatusCode::CONFLICT, Some("rev")));
    assert_eq!(kim.read(&at).await["can"]["decide"], false);

    kim.write(&claim, json!({ "take_over": true })).await;
    assert!(kim.read(&at).await["history"].to_string().contains("Took over from rev"));
    assert_eq!(app.count("SELECT count(*) FROM audit_log WHERE action = 'submission.take_over' AND target_user_id = $1", ada.id).await, 1);
    kim.write(&format!("{at}/release"), json!({})).await;
    assert_eq!(kim.read(&at).await["claim"], Value::Null);
    // A claim runs out on its own.
    rev.write(&claim, json!({})).await;
    app.exec("UPDATE submissions SET claim_until = now() - interval '1 second'").await;
    kim.write(&claim, json!({})).await;
    kim.write(&format!("{at}/release"), json!({})).await;

    let stale = rev.read(&at).await["version"].clone();
    rev.write(&format!("{at}/recheck"), json!({})).await;
    assert!(rev.read(&at).await["version"].as_i64() > stale.as_i64());
    let res = decide(&mut rev, &games, id, json!({ "outcome": "approved", "version": stale })).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);
    assert_eq!(ok(&decide(&mut rev, &games, id, approve()).await)["status"], "approved");
    assert_eq!(decide(&mut kim, &games, id, approve()).await.status, StatusCode::CONFLICT, "already decided");
    assert_eq!(kim.send(&format!("{at}/recheck"), json!({})).await.status, StatusCode::CONFLICT);
    app.finish().await;
}

#[tokio::test]
async fn an_appeal_takes_back_only_the_time_that_is_still_free() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let ada = person(&app, "Ada").await;
    let mut boss = person(&app, "Boss").await;
    let mut kim = person(&app, "Kim").await;
    let games = program(&app, "games").await;
    member(&app, &games, &boss, "lead").await;
    member(&app, &games, &kim, "final").await;
    connect(&app, &games, &ada, ALL).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 2.0 * H).await;
    let first = submit(&app, &games, &ada, "g-1", "ada/site", 2.0 * H).await;
    ok(&decide(&mut boss, &games, first, reject()).await);
    ok(&second(&mut kim, &games, first, true, "").await);
    counted(&app, &ada, "ada/site", ago(2.0), ago(2.0) + H).await;
    let other = submit(&app, &games, &ada, "g-2", "ada/site", 3.0 * H).await;
    ok(&api(&app, &games, &format!("{INTAKE}/{first}/appeal"), Some(json!({ "text": "Please look again." }))).await);
    let work = boss.read(&base(&games, first)).await;
    assert_eq!((work["counted_secs"].as_i64(), work["stretches"].as_array().unwrap().len()), (Some(0), 0), "the other holds it now");
    assert_eq!(boss.read(&base(&games, other)).await["counted_secs"], 3 * 3600);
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
async fn checks_and_github_say_what_they_noticed_and_only_cited_ones_leave_the_team() {
    let api_url = fake_github().await;
    let app = TestApp::with(&[("PARALLAX_GITHUB_API", &api_url), ("PARALLAX_GITHUB_TOKEN", "ghp_synthetic")]).await;
    let _ = app.st.second_roll.set(|| 1);
    let mut ada = person(&app, "Ada").await;
    let zed = person(&app, "Zed").await;
    let mut boss = person(&app, "Boss").await;
    let games = program(&app, "games").await;
    member(&app, &games, &boss, "lead").await;
    connect(&app, &games, &ada, ALL).await;
    connect(&app, &games, &zed, ALL).await;

    let start = ago(3.0) + 8.0 * H;
    // Twelve stretches that two accounts have to the millisecond.
    for k in 0..12 {
        let at = start + k as f64 * 600.0 + 0.125;
        counted(&app, &ada, "ada/site", at, at + 500.0).await;
        counted(&app, &zed, "ada/site", at, at + 500.0).await;
    }
    beat(&app, &ada, start, 120, 30).await;
    for p in [&ada, &zed] {
        commit(&app, p, "ada/site", SHA, start + 60.0, 40).await;
    }
    commit(&app, &ada, "ada/site", "dddd444", start + 120.0, 9000).await;
    app.exec(&format!(
        "INSERT INTO proof_requests (user_id, device_id, reason, day, start_ts, end_ts, due_ts)
         SELECT user_id, id, 'random', '{}', {start}, {}, 1 FROM devices WHERE user_id = {}",
        date(start), start + 600.0, ada.id
    ))
    .await;

    let theirs = submit(&app, &games, &zed, "z-1", "ada/site", H).await;
    let id = submit(&app, &games, &ada, "a-1", "ada/site", H).await;
    let at = base(&games, id);
    let work = boss.read(&at).await;
    let found = ids(&work["checks"]);
    for check in ["regular_input", "copied_record", "shared_commits", "large_commit", "repo_elsewhere", "proof_missed"] {
        assert!(found.contains(&check), "{check} in {found:?}");
    }
    assert!(ids(&work["clear"]).contains(&"regular_prompts") && !ids(&work["clear"]).contains(&"repo_fork"), "{}", work["clear"]);
    assert_eq!(work["github"]["state"], "waiting", "the request to send never asks GitHub");
    let regular = work["checks"].as_array().unwrap().iter().find(|c| c["id"] == "regular_input").unwrap();
    assert!(regular["evidence"][0]["start_ms"].is_i64() && !regular["honest"].as_str().unwrap().is_empty(), "{regular}");
    assert!(!work["checks"].to_string().contains("zed"), "another account is never named: {}", work["checks"]);
    assert!(work["others"].as_array().unwrap().iter().any(|o| o["id"] == theirs && o["same_repo"] == true && o["username"] == "zed"));
    let levels: Vec<&str> = work["checks"].as_array().unwrap().iter().map(|c| c["level"].as_str().unwrap()).collect();
    assert!(levels.windows(2).all(|w| w[0] >= w[1]), "notices first: {levels:?}");

    submissions::run::github_tick(&app.st).await.unwrap();
    let work = boss.read(&at).await;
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
    ok(&decide(&mut boss, &games, id, decision).await);
    let res = api(&app, &games, &format!("{INTAKE}/{id}"), None).await;
    assert!(!res.body.contains("zed") && !res.body.contains("repo_fork") && !res.body.contains("evidence"), "{}", res.body);
    assert_eq!(ids(&ok(&res)["decision"]["checks"]), ["regular_input", "copied_record", "repo_elsewhere"]);
    let told = ada.get("/settings/export").await.json()["submissions"].to_string();
    assert!(!told.contains("zed") && !told.contains("evidence"), "{told}");

    // Closed evidence is closed in the decision that cited it as well.
    disconnect(&app, &games, &ada).await;
    let cited = boss.read(&at).await["decision"]["checks"][0].clone();
    assert_eq!((&cited["id"], &cited["evidence"], &cited["level"]), (&json!("regular_input"), &json!([]), &json!("notice")));
    reconnect(&app, &games, &ada).await;
    assert_ne!(boss.read(&at).await["decision"]["checks"][0]["evidence"], json!([]));

    // A later submission with the same repository remembers the earlier one.
    app.exec(&format!("UPDATE submissions SET status = 'rejected' WHERE id = {id}")).await;
    let again = submit(&app, &games, &ada, "a-2", "ada/site", H).await;
    let found = boss.read(&base(&games, again)).await;
    let found = ids(&found["checks"]);
    assert!(found.contains(&"repo_again") && found.contains(&"earlier_decision"), "{found:?}");
    app.finish().await;
}

#[tokio::test]
async fn merges_later_work_arrived_commits_and_bans_are_read_rightly() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let ada = person(&app, "Ada").await;
    let eve = person(&app, "Eve").await;
    let mut boss = person(&app, "Boss").await;
    let mut kim = person(&app, "Kim").await;
    let games = program(&app, "games").await;
    member(&app, &games, &boss, "lead").await;
    member(&app, &games, &kim, "final").await;
    connect(&app, &games, &ada, ALL).await;
    counted(&app, &ada, "ada/old", ago(3.0), ago(3.0) + 2.0 * H).await;
    commit(&app, &ada, "ada/old", "aaaa111", ago(3.0) + 60.0, 40).await;
    commit(&app, &eve, "ada/old", "aaaa111", ago(3.0) + 60.0, 40).await;
    app.exec(&format!("UPDATE commits SET via = 'arrived' WHERE user_id = {}", eve.id)).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/old", H).await;
    app.exec(&format!(
        "INSERT INTO projects (user_id, id, first_seen, last_seen) VALUES ({id}, 'ada/new', 0, 0);
         INSERT INTO project_aliases (user_id, alias, canonical) VALUES ({id}, 'ada/old', 'ada/new')",
        id = ada.id
    ))
    .await;
    let at = base(&games, id);
    let recheck = format!("{at}/recheck");
    boss.write(&recheck, json!({})).await;
    let work = boss.read(&at).await;
    assert_eq!((&work["projects"], work["stretches"][0]["project"].as_str()), (&json!(["ada/new"]), Some("ada/new")));
    assert_eq!((work["counted_now_secs"].as_i64(), work["commits"].as_array().unwrap().len()), (Some(7200), 1));
    assert!(ids(&work["clear"]).contains(&"time_changed"), "{}", work["checks"]);
    assert!(ids(&work["clear"]).contains(&"shared_commits"), "a commit that only arrived there: {}", work["checks"]);

    // Work done after sending is not a change to what was sent; a late upload of earlier work is.
    app.exec(&format!("UPDATE submissions SET submitted_at = to_timestamp({})", ago(2.0))).await;
    counted(&app, &ada, "ada/new", ago(1.0), ago(1.0) + H).await;
    boss.write(&recheck, json!({})).await;
    assert!(ids(&boss.read(&at).await["clear"]).contains(&"time_changed"));
    counted(&app, &ada, "ada/new", ago(3.0) + 5.0 * H, ago(3.0) + 6.0 * H).await;
    boss.write(&recheck, json!({})).await;
    assert!(ids(&boss.read(&at).await["checks"]).contains(&"time_changed"));

    // A ban stops an approval, at either look.
    assert_eq!(ok(&decide(&mut boss, &games, id, reject()).await)["status"], "second_look");
    ok(&second(&mut kim, &games, id, false, "Look again.").await);
    assert_eq!(ok(&decide(&mut boss, &games, id, approve()).await)["status"], "second_look");
    app.exec("UPDATE users SET trust = 'banned' WHERE username = 'ada'").await;
    let res = second(&mut kim, &games, id, true, "").await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);
    ok(&second(&mut kim, &games, id, false, "Banned since.").await);
    let res = decide(&mut boss, &games, id, approve()).await;
    assert!(res.status == StatusCode::CONFLICT && res.body.contains("banned"), "{}", res.body);
    ok(&decide(&mut boss, &games, id, reject()).await);
    app.finish().await;
}

#[tokio::test]
async fn repository_links_are_read_as_people_copy_them() {
    let api_url = fake_github().await;
    let app = TestApp::with(&[("PARALLAX_GITHUB_API", &api_url), ("PARALLAX_GITHUB_TOKEN", "ghp_synthetic")]).await;
    let ada = person(&app, "Ada").await;
    let mut boss = person(&app, "Boss").await;
    let games = program(&app, "games").await;
    member(&app, &games, &boss, "lead").await;
    connect(&app, &games, &ada, ALL).await;
    let mut ids_sent = Vec::new();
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
        let mut body = sent("ada", project, project, H);
        body["repo_url"] = json!(link);
        ids_sent.push(ok(&api(&app, &games, INTAKE, Some(body)).await)["id"].as_i64().unwrap());
    }
    app.exec("UPDATE commits SET via = 'arrived'").await;
    submissions::run::github_tick(&app.st).await.unwrap();

    let at = base(&games, ids_sent[0]);
    let work = boss.read(&at).await;
    assert_eq!(work["github"]["repos"][0]["url"], "https://github.com/team/site");
    assert_eq!((work["github"]["repos"].as_array().unwrap().len(), work["github"]["repos"][0]["unseen"].as_i64()), (1, Some(3)));
    assert!(ids(&work["checks"]).contains(&"repo_other_people"), "{}", work["checks"]);

    // Asking again leaves the last answer in place until the next one.
    boss.write(&format!("{at}/recheck"), json!({})).await;
    let again = boss.read(&at).await;
    assert_eq!((again["github"]["state"].as_str(), &again["github"]["repos"]), (Some("waiting"), &work["github"]["repos"]));
    assert!(ids(&again["checks"]).contains(&"repo_other_people"), "{}", again["checks"]);

    let other = boss.read(&base(&games, ids_sent[1])).await;
    assert_eq!(other["github"]["state"], "done", "{}", other["github"]);
    assert_eq!(other["github"]["repos"][0]["error"], "not a GitHub link, so GitHub was not asked");
    assert!(!ids(&other["clear"]).iter().chain(&ids(&other["checks"])).any(|c| *c == "repo_unreadable"), "{other}");
    assert!(!ids(&other["clear"]).iter().any(|c| c.starts_with("repo_fork") || c.starts_with("repo_missing")), "{}", other["clear"]);

    let broken = boss.read(&base(&games, ids_sent[2])).await;
    assert_eq!(broken["github"]["state"], "done", "{}", broken["github"]);
    assert!(ids(&broken["checks"]).contains(&"repo_unreadable"), "{}", broken["checks"]);
    app.finish().await;
}

type Received = Arc<Mutex<Vec<(HeaderMap, String)>>>;

/// A program's receiver on this computer, keeping what it was sent.
async fn receiver() -> (String, Received) {
    async fn keep(State(got): State<Received>, headers: HeaderMap, body: String) {
        got.lock().unwrap().push((headers, body));
    }
    let got: Received = Default::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://127.0.0.1:{}/hook", listener.local_addr().unwrap().port());
    let app = Router::new().route("/hook", post(keep)).with_state(got.clone());
    tokio::spawn(async move { axum::serve(listener, app).await });
    (url, got)
}

#[tokio::test]
async fn webhooks_tell_a_program_what_became_of_its_submissions() {
    let (url, got) = receiver().await;
    // Without the switch a local address is like any other that is not https.
    let strict = TestApp::new().await;
    let mut boss = person(&strict, "Boss").await;
    let games = program(&strict, "games").await;
    member(&strict, &games, &boss, "lead").await;
    let res = boss.send("/api/programs/games/developers/webhooks", json!({ "url": url })).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.body);
    strict.finish().await;

    let app = TestApp::with(&[("PARALLAX_LOCAL_WEBHOOKS", "1")]).await;
    let _ = app.st.second_roll.set(|| 1);
    let ada = person(&app, "Ada").await;
    let mut boss = person(&app, "Boss").await;
    let mut kim = person(&app, "Kim").await;
    let games = program(&app, "games").await;
    member(&app, &games, &boss, "lead").await;
    member(&app, &games, &kim, "final").await;
    connect(&app, &games, &ada, ALL).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 2.0 * H).await;
    let hooks = "/api/programs/games/developers/webhooks";
    for bad in ["http://example.com/hook", "http://10.0.0.1/hook", "https://127.0.0.1/hook", "ftp://localhost/hook"] {
        assert_eq!(boss.send(hooks, json!({ "url": bad })).await.status, StatusCode::BAD_REQUEST, "{bad}");
    }
    let added = boss.write(hooks, json!({ "url": url })).await;
    let (hook, secret) = (added["id"].as_i64().unwrap(), added["secret"].as_str().unwrap().to_string());

    let sent_out = || async {
        parallax_server::webhooks::deliver_due(&app.st).await.unwrap();
        let taken: Vec<(HeaderMap, String)> = std::mem::take(&mut *got.lock().unwrap());
        taken
            .into_iter()
            .map(|(h, body)| {
                let header = |name: &str| h[name].to_str().unwrap().to_string();
                let at: i64 = header("parallax-timestamp").parse().unwrap();
                assert_eq!(header("parallax-signature"), parallax_server::webhooks::signature(&secret, at, body.as_bytes()));
                let id: i64 = header("parallax-delivery").parse().unwrap();
                assert_eq!(header("parallax-signature-v2"), parallax_server::webhooks::signature_v2(&secret, id, at, body.as_bytes()));
                let value: Value = serde_json::from_str(&body).unwrap();
                assert_eq!(header("parallax-event"), value["event"].as_str().unwrap());
                (header("parallax-delivery"), value)
            })
            .collect::<Vec<_>>()
    };

    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let at = base(&games, id);
    boss.write(&format!("{at}/notes"), json!({ "body": "secret note" })).await;
    let decision = json!({ "outcome": "rejected", "reasons": ["outside_rules"], "message": "Games only.", "note": "secret note" });
    ok(&decide(&mut boss, &games, id, decision).await);
    assert!(sent_out().await.is_empty(), "a first opinion is not sent");
    ok(&second(&mut kim, &games, id, true, "secret note").await);
    let told = sent_out().await;
    assert_eq!(told.len(), 1);
    let (first_id, decided) = told[0].clone();
    assert_eq!((decided["event"].as_str(), decided["data"]["kind"].as_str(), decided["data"]["status"].as_str()),
               (Some("submission.decided"), Some("decision"), Some("rejected")));
    assert_eq!((&decided["data"]["external_id"], &decided["data"]["decision"]["message"]), (&json!("g-1"), &json!("Games only.")));
    for secret in ["secret note", "boss", "Boss", "kim", "Kim", "history", "evidence"] {
        assert!(!decided.to_string().contains(secret), "{secret}: {decided}");
    }

    boss.write(&format!("{at}/reopen"), json!({ "reason": "Decided by mistake." })).await;
    let told = sent_out().await;
    assert_eq!((told[0].1["event"].as_str(), told[0].1["data"]["reason"].as_str(), told[0].1["data"]["status"].as_str()),
               (Some("submission.reopened"), Some("Decided by mistake."), Some("waiting")));

    // Removing the app while it waits is told once, and again after connecting and removing again.
    for _ in 0..2 {
        disconnect(&app, &games, &ada).await;
        let told = sent_out().await;
        assert_eq!(told.len(), 1);
        assert_eq!((told[0].1["event"].as_str(), told[0].1["data"]["id"].as_i64()), (Some("submission.closed"), Some(id)));
        assert!(sent_out().await.is_empty());
        reconnect(&app, &games, &ada).await;
        assert!(sent_out().await.is_empty());
    }
    // Running out is the same as removing it.
    app.exec("UPDATE app_grants SET expires_at = now() - interval '1 second'").await;
    assert_eq!(sent_out().await[0].1["event"], "submission.closed");

    // Sent again, it is the same delivery with the same body, not what the submission says now.
    let resend = "/api/programs/games/developers/deliveries/resend";
    boss.write(resend, json!({ "id": first_id.parse::<i64>().unwrap() })).await;
    let again = sent_out().await;
    assert_eq!(again, [(first_id, decided)]);

    boss.write(&format!("{hooks}/test"), json!({ "id": hook })).await;
    assert_eq!(boss.send(&format!("{hooks}/test"), json!({ "id": hook })).await.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(sent_out().await[0].1["event"], "webhook.test");

    let dev = boss.read("/api/programs/games/developers").await;
    assert_eq!((dev["webhooks"][0]["id"].as_i64(), dev["webhooks"][0]["last_status"].as_i64()), (Some(hook), Some(200)));
    assert_eq!((dev["deliveries"][0]["state"].as_str(), dev["deliveries"][0]["event"].as_str()), (Some("sent"), Some("webhook.test")));
    for _ in 0..2 {
        boss.write(hooks, json!({ "url": url })).await;
    }
    assert_eq!(boss.send(hooks, json!({ "url": url })).await.status, StatusCode::BAD_REQUEST, "three at most");
    boss.write(&format!("{hooks}/delete"), json!({ "id": hook })).await;
    assert_eq!(boss.read("/api/programs/games/developers").await["webhooks"].as_array().unwrap().len(), 2);
    app.finish().await;
}

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A sent picture check about ten minutes from `at`: the request and the picture's time.
async fn picture(app: &TestApp, folder: &Folder, p: &Person<'_>, at: f64, reason: &str) -> (i64, i64) {
    let c = app.st.pool.get().await.unwrap();
    let request: i64 = c
        .query_one(
            &format!(
                "INSERT INTO proof_requests (user_id, device_id, reason, day, start_ts, end_ts, due_ts, sent_at)
                 SELECT user_id, id, '{reason}', '{}', {at}, {}, {}, now() FROM devices WHERE user_id = {} RETURNING id",
                date(at), at + 600.0, now() + DAY, p.id
            ),
            &[],
        )
        .await
        .unwrap()
        .get(0);
    let at_ms = (at * 1000.0) as i64;
    std::fs::create_dir_all(folder.0.join(request.to_string())).unwrap();
    std::fs::write(folder.0.join(request.to_string()).join(at_ms.to_string()), b"\x89PNG\r\n\x1a\nx").unwrap();
    c.execute("INSERT INTO proof_pictures (request_id, at_ms, bytes, mime) VALUES ($1, $2, 9, 'image/png')", &[&request, &at_ms])
        .await
        .unwrap();
    (request, at_ms)
}

#[tokio::test]
async fn each_program_answers_a_picture_check_for_itself() {
    let folder = Folder(std::env::temp_dir().join(format!("parallax-review-answers-{}-{}", std::process::id(), now())));
    let app = TestApp::with(&[("PARALLAX_PROOF_DIR", folder.0.to_str().unwrap())]).await;
    let _ = app.st.second_roll.set(|| 1);
    let mut ada = person(&app, "Ada").await;
    let mut gia = person(&app, "Gia").await;
    let mut tom = person(&app, "Tom").await;
    let games = program(&app, "games").await;
    let tools = program(&app, "tools").await;
    member(&app, &games, &gia, "lead").await;
    member(&app, &tools, &tom, "lead").await;
    connect(&app, &games, &ada, ALL).await;
    connect(&app, &tools, &ada, ALL).await;
    let start = ago(3.0) + 8.0 * H;
    counted(&app, &ada, "ada/site", start, start + 2.0 * H).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let other = submit(&app, &tools, &ada, "t-1", "ada/site", H).await;
    let request = picture(&app, &folder, &ada, start, "random").await;
    let (games_at, tools_at) = (base(&games, id), base(&tools, other));

    let pic = |at: &str| format!("{at}/pictures/{}/{}", request.0, request.1);
    let res = gia.get(&pic(&games_at)).await;
    assert_eq!((res.status, res.headers[header::CONTENT_TYPE].to_str().unwrap()), (StatusCode::OK, "image/png"), "{}", res.body);
    assert_eq!(tom.get(&pic(&games_at)).await.status, StatusCode::NOT_FOUND);
    assert_eq!(ada.get(&pic(&games_at)).await.status, StatusCode::NOT_FOUND);

    let not_ok = json!({ "decision": "not_ok", "note": "A film." });
    let answer = |at: &str| format!("{at}/proof/{}", request.0);
    assert_eq!(tom.send(&answer(&games_at), not_ok.clone()).await.status, StatusCode::NOT_FOUND);
    gia.write(&answer(&games_at), not_ok.clone()).await;
    assert!(ids(&gia.read(&games_at).await["checks"]).contains(&"proof_not_ok"), "at once");
    let res = gia.send(&answer(&games_at), json!({ "decision": "ok" })).await;
    assert_eq!((res.status, res.json()["error"].as_str()), (StatusCode::CONFLICT, Some("This has already been answered.")));
    // The other program is told nothing of it.
    let work = tom.read(&tools_at).await;
    assert_eq!((&work["proof"]["requests"][0]["status"], &work["proof"]["requests"][0]["note"]), (&json!("sent"), &Value::Null));
    assert!(!work.to_string().contains("A film") && !ids(&work["checks"]).contains(&"proof_not_ok"), "{work}");
    tom.write(&answer(&tools_at), json!({ "decision": "ok" })).await;
    assert_eq!(gia.read(&games_at).await["proof"]["requests"][0]["note"], "A film.");

    // The person's computer shows one answer, and the request can no longer be taken back.
    let list = app.api(axum::http::Method::GET, "/api/v1/proof", None, Some(&ada.token)).await;
    assert_eq!(ok(&list)["requests"][0]["status"], "ok", "the newest program answer");
    let back = app.api(axum::http::Method::DELETE, &format!("/api/v1/proof/{}/pictures", request.0), None, Some(&ada.token)).await;
    assert_eq!(back.status, StatusCode::CONFLICT, "{}", back.body);
    let activity = ada.get("/api/app/activity").await.body;
    assert!(activity.contains("A reviewer of GAMES looked at pictures you sent"), "{activity}");
    assert!(activity.contains("A reviewer of TOOLS answered one of your checks"), "{activity}");

    // Thirty days after the first answer anyone gave.
    let purged = "SELECT count(*) FROM proof_requests WHERE purged_at IS NOT NULL AND user_id = $1";
    let dir = folder.0.as_path();
    parallax_server::proof::purge(&app.st, dir, now()).await.unwrap();
    assert_eq!(app.count(purged, ada.id).await, 0);
    app.exec("UPDATE proof_answers SET answered_at = now() - interval '31 days' WHERE decision = 'not_ok'").await;
    parallax_server::proof::purge(&app.st, dir, now()).await.unwrap();
    assert_eq!(app.count(purged, ada.id).await, 1);
    assert_eq!(gia.get(&pic(&games_at)).await.status, StatusCode::NOT_FOUND);
    app.finish().await;
}

#[tokio::test]
async fn the_same_time_sent_to_two_programs_is_shown_to_site_staff_only() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    let mut staff = person(&app, "Sue").await;
    let mut gia = person(&app, "Gia").await;
    site_role(&app, &staff, "reviewer").await;
    let games = program(&app, "games").await;
    let tools = program(&app, "tools").await;
    member(&app, &games, &gia, "lead").await;
    connect(&app, &games, &ada, ALL).await;
    connect(&app, &tools, &ada, ALL).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 2.0 * H).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let before = staff.read("/api/app/review/@ada").await;
    assert!(!before.to_string().contains("two_programs"), "{before}");
    submit(&app, &tools, &ada, "t-1", "ada/site", H).await;
    let page = staff.read("/api/app/review/@ada").await;
    assert!(page.to_string().contains("two_programs") && page.to_string().contains("2h to GAMES and to TOOLS"), "{page}");
    let work = gia.read(&base(&games, id)).await.to_string();
    for word in ["two_programs", "TOOLS", "tools", "t-1"] {
        assert!(!work.contains(word), "{word}: {work}");
    }
    app.finish().await;
}

mod common;

use axum::http::StatusCode;
use common::review::*;
use common::TestApp;
use parallax_server::util::now;
use serde_json::{json, Value};

async fn invite(lead: &mut Person<'_>, program: &Program) -> String {
    let made = lead.write(&format!("/api/programs/{}/team/invite", program.slug), json!({ "role": "reviewer" })).await;
    made["url"].as_str().unwrap().split("/review/join/").nth(1).unwrap().to_string()
}

/// Input on every sample, one a minute.
async fn typing(app: &TestApp, p: &Person<'_>, start: f64, minutes: i64) {
    app.exec(&format!(
        "INSERT INTO events (device_id, seq, ts, kind, body)
         SELECT d.id, 2000000 + n, {start} + 60 * n, 'present', jsonb_build_object('input', 'fffffffffffffff')
         FROM devices d, generate_series(1, {minutes}) n WHERE d.user_id = {}",
        p.id
    ))
    .await;
}

fn check<'a>(work: &'a Value, id: &str) -> &'a Value {
    work["checks"].as_array().unwrap().iter().find(|c| c["id"] == id).unwrap_or_else(|| panic!("{id} in {}", work["checks"]))
}

#[tokio::test]
async fn invites_go_with_the_lead_who_made_them() {
    let app = TestApp::new().await;
    let mut ann = person(&app, "Ann").await;
    let mut lee = person(&app, "Lee").await;
    let mut joe = person(&app, "Joe").await;
    let games = program(&app, "games").await;
    member(&app, &games, &ann, "lead").await;
    member(&app, &games, &lee, "lead").await;
    for change in ["role", "remove"] {
        app.exec(&format!("UPDATE program_members SET role = 'lead' WHERE user_id = {}", lee.id)).await;
        let code = invite(&mut lee, &games).await;
        let kept = invite(&mut ann, &games).await;
        ann.write(&format!("/api/programs/games/team/{change}"), json!({ "username": "lee", "role": "reviewer" })).await;
        let res = joe.get(&format!("/api/programs/invites/{code}")).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{change}: {}", res.body);
        assert_eq!(joe.get(&format!("/api/programs/invites/{kept}")).await.status, StatusCode::OK, "{change}");
    }
    app.finish().await;
}

#[tokio::test]
async fn picture_checks_count_only_where_they_fall_on_the_submitted_time() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    let mut boss = person(&app, "Boss").await;
    let games = program(&app, "games").await;
    member(&app, &games, &boss, "lead").await;
    connect(&app, &games, &ada, ALL).await;
    let start = ago(3.0) + 8.0 * H;
    counted(&app, &ada, "ada/site", start, start + 2.0 * H).await;
    counted(&app, &ada, "ada/diary", start + 5.0 * H, start + 6.0 * H).await;
    app.exec(&format!(
        "INSERT INTO proof_requests (user_id, device_id, reason, day, start_ts, end_ts, due_ts)
         SELECT user_id, id, 'random', '{}', {}, {}, 1 FROM devices WHERE user_id = {}",
        date(start),
        start + 5.0 * H,
        start + 5.0 * H + 600.0,
        ada.id
    ))
    .await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let work = boss.read(&base(&games, id)).await;
    assert!(!ids(&work["checks"]).contains(&"proof_missed"), "{}", work["checks"]);
    app.finish().await;
}

#[tokio::test]
async fn an_appeal_closes_when_the_participant_removes_the_program() {
    let app = TestApp::with(&[("PARALLAX_LOCAL_WEBHOOKS", "1")]).await;
    let _ = app.st.second_roll.set(|| 1);
    let ada = person(&app, "Ada").await;
    let mut boss = person(&app, "Boss").await;
    let mut kim = person(&app, "Kim").await;
    let mut lee = person(&app, "Lee").await;
    let games = program(&app, "games").await;
    member(&app, &games, &boss, "lead").await;
    member(&app, &games, &kim, "final").await;
    member(&app, &games, &lee, "reviewer").await;
    connect(&app, &games, &ada, ALL).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 2.0 * H).await;
    boss.write("/api/programs/games/developers/webhooks", json!({ "url": "http://127.0.0.1:9/hook" })).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    ok(&decide(&mut boss, &games, id, reject()).await);
    ok(&second(&mut kim, &games, id, true, "").await);
    ok(&api(&app, &games, &format!("{INTAKE}/{id}/appeal"), Some(json!({ "text": "Please." }))).await);
    disconnect(&app, &games, &ada).await;

    let res = decide(&mut lee, &games, id, approve()).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "before the background pass: {}", res.body);
    assert!(res.body.contains("the appeal is closed"), "{}", res.body);

    parallax_server::webhooks::deliver_due(&app.st).await.unwrap();
    let work = boss.read(&base(&games, id)).await;
    assert!(work["history"].to_string().contains("Appeal closed: the participant removed the program"), "{}", work["history"]);
    assert_eq!(work["status"], "rejected");
    let out = ok(&api(&app, &games, &format!("{INTAKE}/{id}"), None).await);
    assert!(out["appeal"]["answered_ms"].is_i64(), "{out}");
    assert_eq!(app.count("SELECT count(*) FROM webhook_deliveries WHERE event = 'submission.closed' AND $1::bigint > 0", 1).await, 1);

    let res = boss.send(&format!("{}/reopen", base(&games, id)), json!({ "reason": "Again." })).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);
    assert!(res.body.contains("cannot be reopened"), "{}", res.body);
    app.finish().await;
}

#[tokio::test]
async fn a_merge_after_sending_never_shows_a_hidden_project() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    let mut boss = person(&app, "Boss").await;
    let games = program(&app, "games").await;
    member(&app, &games, &boss, "lead").await;
    connect(&app, &games, &ada, ALL).await;
    let start = ago(3.0);
    counted(&app, &ada, "ada/old", start, start + 2.0 * H).await;
    counted(&app, &ada, "ada/site", start + 3.0 * H, start + 4.0 * H).await;
    commit(&app, &ada, "ada/old", "aaaa111", start + 60.0, 40).await;
    let old = submit(&app, &games, &ada, "g-1", "ada/old", H).await;
    let site = submit(&app, &games, &ada, "g-2", "ada/site", H).await;

    // ada/old is merged into a hidden project, and a hidden project into ada/site.
    commit(&app, &ada, "ada/diary", "d1a2b3c", start + 90.0, 40).await;
    commit(&app, &ada, "ada/secret", "5ec4e7a", start + 3.0 * H + 60.0, 40).await;
    app.exec(&format!(
        "INSERT INTO projects (user_id, id, first_seen, last_seen)
           SELECT {u}, p, 0, 0 FROM unnest(ARRAY['ada/old', 'ada/diary', 'ada/site', 'ada/secret']) p
           ON CONFLICT DO NOTHING;
         UPDATE projects SET hidden = TRUE WHERE user_id = {u} AND id IN ('ada/diary', 'ada/secret', 'ada/site');
         INSERT INTO project_aliases (user_id, alias, canonical) VALUES ({u}, 'ada/old', 'ada/diary'), ({u}, 'ada/secret', 'ada/site')",
        u = ada.id
    ))
    .await;

    for (id, sent_as, hidden) in [(old, "ada/old", ["ada/diary", "d1a2b3c"]), (site, "ada/site", ["ada/secret", "5ec4e7a"])] {
        let at = base(&games, id);
        boss.write(&format!("{at}/recheck"), json!({})).await;
        let work = boss.read(&at).await;
        assert_eq!(work["projects"], json!([sent_as]));
        let text = work.to_string();
        for word in hidden {
            assert!(!text.contains(word), "{word}: {text}");
        }
    }
    app.finish().await;
}

#[tokio::test]
async fn a_slack_id_goes_before_a_username_that_reads_the_same() {
    let app = TestApp::new().await;
    // The one with the username joins first, so that order alone does not pick the other.
    let other = person(&app, "u0ada").await;
    let ada = person(&app, "Ada").await;
    let games = program(&app, "games").await;
    connect(&app, &games, &other, ALL).await;
    connect(&app, &games, &ada, ALL).await;
    app.exec(&format!("UPDATE users SET slack_id = 'u0ada' WHERE id = {}", ada.id)).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 2.0 * H).await;
    counted(&app, &other, "u0ada/site", ago(2.0), ago(2.0) + 2.0 * H).await;
    let res = api(&app, &games, INTAKE, Some(sent("u0ada", "g-1", "ada/site", H))).await;
    assert_eq!(res.json()["participant"]["id"], ada.id, "{}", res.body);
    let res = api(&app, &games, "/api/v1/users/u0ada/stats", None).await;
    assert_eq!(res.json()["data"]["user_id"], ada.id.to_string(), "{}", res.body);
    app.finish().await;
}

#[tokio::test]
async fn a_closed_connection_shows_no_picture_setting_and_reading_is_not_logged_as_hours() {
    let folder = std::env::temp_dir().join(format!("parallax-fixes-proof-{}-{}", std::process::id(), now()));
    let app = TestApp::with(&[("PARALLAX_PROOF_DIR", folder.to_str().unwrap())]).await;
    let ada = person(&app, "Ada").await;
    let mut boss = person(&app, "Boss").await;
    let games = program(&app, "games").await;
    member(&app, &games, &boss, "lead").await;
    connect(&app, &games, &ada, ALL).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 2.0 * H).await;
    app.exec(&format!("UPDATE users SET proof_since = {} WHERE id = {}", now(), ada.id)).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    app.exec("UPDATE app_grants SET expires_at = now() + interval '1 day'; DELETE FROM audit_log WHERE action = 'app.read'").await;
    assert_eq!(boss.read(&base(&games, id)).await["proof"]["on"], true);
    assert_eq!(app.count("SELECT count(*) FROM audit_log WHERE action = 'app.read' AND target_user_id = $1", ada.id).await, 0);
    assert_eq!(app.count("SELECT count(*) FROM app_grants WHERE expires_at > now() + interval '89 days' AND user_id = $1", ada.id).await, 1);
    disconnect(&app, &games, &ada).await;
    assert_eq!(boss.read(&base(&games, id)).await["proof"]["on"], false);
    let _ = std::fs::remove_dir_all(folder);
    app.finish().await;
}

#[tokio::test]
async fn evidence_of_input_stays_within_the_submitted_time() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    let mut boss = person(&app, "Boss").await;
    let games = program(&app, "games").await;
    member(&app, &games, &boss, "lead").await;
    connect(&app, &games, &ada, ALL).await;
    let start = ago(3.0) + 2.0 * H;
    counted(&app, &ada, "ada/diary", start, start + 2.0 * H).await;
    counted(&app, &ada, "ada/site", start + 2.0 * H, start + 3.0 * H).await;
    counted(&app, &ada, "ada/diary", start + 3.0 * H, start + 5.0 * H).await;
    typing(&app, &ada, start, 300).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let work = boss.read(&base(&games, id)).await;
    let (from, to) = (&work["stretches"][0]["start_ms"], &work["stretches"][0]["end_ms"]);
    for id in ["unbroken_input", "dense_input"] {
        for item in check(&work, id)["evidence"].as_array().unwrap() {
            assert!(item["start_ms"].as_i64() >= from.as_i64() && item["end_ms"].as_i64() <= to.as_i64(), "{id} {item} {from} {to}");
        }
    }
    app.finish().await;
}

#[tokio::test]
async fn each_matched_stretch_of_another_account_is_shown_on_its_own() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    let zed = person(&app, "Zed").await;
    let mut boss = person(&app, "Boss").await;
    let games = program(&app, "games").await;
    member(&app, &games, &boss, "lead").await;
    connect(&app, &games, &ada, ALL).await;
    let start = ago(3.0) + 8.0 * H;
    for k in 0..12 {
        let at = start + k as f64 * H + 0.125;
        counted(&app, &ada, "ada/site", at, at + 500.0).await;
        counted(&app, &zed, "ada/site", at, at + 500.0).await;
    }
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let work = boss.read(&base(&games, id)).await;
    let evidence = check(&work, "copied_record")["evidence"].as_array().unwrap().clone();
    assert!(evidence.len() > 1, "{evidence:?}");
    for item in &evidence {
        assert_eq!(item["end_ms"].as_i64().unwrap() - item["start_ms"].as_i64().unwrap(), 500_000, "{item}");
    }
    app.finish().await;
}

#[tokio::test]
async fn a_second_round_shows_what_came_before_and_the_participant_sees_the_evidence() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let mut ada = person(&app, "Ada").await;
    let mut boss = person(&app, "Boss").await;
    let mut kim = person(&app, "Kim").await;
    let games = program(&app, "games").await;
    member(&app, &games, &boss, "lead").await;
    member(&app, &games, &kim, "final").await;
    connect(&app, &games, &ada, ALL).await;
    let start = ago(3.0) + 2.0 * H;
    counted(&app, &ada, "ada/site", start, start + 5.0 * H).await;
    typing(&app, &ada, start, 300).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let at = base(&games, id);
    let changes = json!({ "outcome": "changes", "reasons": ["other"], "message": "Add a readme." });
    ok(&decide(&mut kim, &games, id, changes).await);
    assert_eq!(boss.read(&at).await["decision"]["by"], "kim");

    assert_eq!(submit(&app, &games, &ada, "g-1", "ada/site", 2.0 * H).await, id);
    let work = boss.read(&at).await;
    assert_eq!((&work["earlier"]["by"], &work["earlier"]["round"], &work["earlier"]["outcome"]), (&json!("kim"), &json!(1), &json!("changes")));
    assert_eq!(work["sent_back"], Value::Null);
    ok(&decide(&mut kim, &games, id, reject()).await);
    ok(&second(&mut boss, &games, id, false, "Look again.").await);
    let work = kim.read(&at).await;
    assert_eq!((&work["sent_back"]["by"], &work["sent_back"]["note"]), (&json!("boss"), &json!("Look again.")), "{work}");

    let cited = json!({ "outcome": "approved", "checks": ["unbroken_input"] });
    assert_eq!(ok(&decide(&mut kim, &games, id, cited).await)["status"], "second_look");
    ok(&second(&mut boss, &games, id, true, "").await);
    let mine = ada.read("/api/app/apps/reviews").await["reviews"][0].clone();
    assert_eq!(mine["connected"], true);
    assert!(mine["appeal_until_ms"].is_null(), "nothing to appeal: {mine}");
    let evidence = &mine["decision"]["checks"][0]["evidence"][0];
    assert!(evidence["start_ms"].is_i64() && evidence["text"].is_string() && evidence["day"].is_string(), "{mine}");
    disconnect(&app, &games, &ada).await;
    let mine = ada.read("/api/app/apps/reviews").await["reviews"][0].clone();
    assert_eq!((&mine["connected"], &mine["decision"]["checks"][0]["evidence"]), (&json!(false), &json!([])));
    app.finish().await;
}

#[tokio::test]
async fn deliveries_go_out_even_when_closing_cannot_be_announced() {
    let app = TestApp::with(&[("PARALLAX_LOCAL_WEBHOOKS", "1")]).await;
    let mut boss = person(&app, "Boss").await;
    let games = program(&app, "games").await;
    member(&app, &games, &boss, "lead").await;
    let hooks = "/api/programs/games/developers/webhooks";
    let hook = boss.write(hooks, json!({ "url": "http://127.0.0.1:9/hook" })).await["id"].clone();
    boss.write(&format!("{hooks}/test"), json!({ "id": hook })).await;
    app.exec("ALTER TABLE submissions RENAME COLUMN told_closed TO broken").await;
    parallax_server::webhooks::deliver_due(&app.st).await.unwrap();
    assert_eq!(app.count("SELECT count(*) FROM webhook_deliveries WHERE attempts > 0 AND $1::bigint > 0", 1).await, 1);
    app.finish().await;
}

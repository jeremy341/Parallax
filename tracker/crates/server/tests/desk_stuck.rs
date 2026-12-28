//! Submissions nobody could finish, and what of them is told to whom. All data here is made up.

mod common;

use axum::http::StatusCode;
use common::review::*;
use common::TestApp;
use serde_json::{json, Value};

/// A lead, a reviewer and a final reviewer of `games`, and Ada connected to it.
struct Team<'a> {
    ada: Person<'a>,
    lee: Person<'a>,
    rev: Person<'a>,
    fin: Person<'a>,
    games: Program,
}

async fn team(app: &TestApp) -> Team<'_> {
    let _ = app.st.second_roll.set(|| 1);
    let ada = person(app, "Ada").await;
    let lee = person(app, "Lee").await;
    let rev = person(app, "Rev").await;
    let fin = person(app, "Fin").await;
    let games = program(app, "games").await;
    for (p, role) in [(&lee, "lead"), (&rev, "reviewer"), (&fin, "final")] {
        member(app, &games, p, role).await;
    }
    connect(app, &games, &ada, ALL).await;
    for (n, project) in [(3.0, "ada/site"), (4.0, "ada/tool"), (5.0, "ada/game")] {
        counted(app, &ada, project, ago(n), ago(n) + 3.0 * H).await;
    }
    Team { ada, lee, rev, fin, games }
}

async fn leaves(app: &TestApp, p: &Person<'_>) {
    app.exec(&format!(
        "UPDATE submissions SET claimed_by = NULL, claim_until = NULL WHERE claimed_by = {id};
         DELETE FROM program_members WHERE user_id = {id}",
        id = p.id
    ))
    .await;
}

fn proposal() -> Value {
    json!({ "outcome": "ban", "days": 30, "message": "You sent time that is not yours.", "note": "zebra ban note" })
}

async fn ban(p: &mut Person<'_>, program: &Program, id: i64, confirm: bool) -> common::Resp {
    let at = base(program, id);
    let version = p.read(&at).await["version"].clone();
    p.send(&format!("{at}/ban"), json!({ "confirm": confirm, "note": "confirmed", "version": version })).await
}

async fn drop_ban(p: &mut Person<'_>, program: &Program, id: i64) -> common::Resp {
    let at = base(program, id);
    let version = p.read(&at).await["version"].clone();
    p.send(&format!("{at}/ban/drop"), json!({ "version": version })).await
}

fn line<'v>(work: &'v Value, text: &str) -> Option<&'v Value> {
    work["history"].as_array().unwrap().iter().find(|e| e["text"] == text)
}

const ALONE: &str = "No second reviewer in this program, so nobody confirmed this.";
const INVOLVED: &str = "Nobody uninvolved could answer this appeal, so someone who took part did.";

#[tokio::test]
async fn a_closed_proposal_stays_between_the_leads_and_who_made_it() {
    let app = TestApp::new().await;
    let Team { ada, mut lee, mut rev, mut fin, games } = team(&app).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let at = base(&games, id);
    for confirm in [false, true] {
        ok(&decide(&mut rev, &games, id, proposal()).await);
        ok(&ban(&mut lee, &games, id, confirm).await);
        for (p, sees) in [(&mut lee, true), (&mut rev, true), (&mut fin, false)] {
            let work = p.read(&at).await;
            for e in work["history"].as_array().unwrap().iter().filter(|e| e["text"] == "Proposed a ban") {
                assert_eq!((e["detail"] == "zebra ban note", e["by"] == "rev"), (sees, sees), "{} {confirm}", p.username);
            }
            if confirm {
                let row = p.read("/api/programs/games/queue?show=done").await["rows"][0].clone();
                assert_eq!((work["decision"]["by"] == "rev", row["decided"]["by"] == "rev"), (sees, sees), "{}", p.username);
            }
        }
    }
    app.finish().await;
}

#[tokio::test]
async fn a_lead_does_not_read_who_acted_on_their_own_submission() {
    let app = TestApp::new().await;
    let Team { mut ada, mut lee, mut rev, games, .. } = team(&app).await;
    member(&app, &games, &ada, "lead").await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let at = base(&games, id);
    lee.write(&format!("{at}/hold"), json!({ "reason": "x" })).await;
    lee.write(&format!("{at}/unhold"), json!({})).await;
    ok(&decide(&mut rev, &games, id, proposal()).await);
    ok(&ban(&mut lee, &games, id, true).await);
    let bans = lee.read("/api/programs/games/bans").await;
    lee.write("/api/programs/games/bans/lift", json!({ "id": bans["rows"][0]["id"], "reason": "x" })).await;
    let audit = "/api/programs/games/audit?size=100";
    let theirs = ada.read(audit).await;
    assert_eq!(theirs["total"], 1, "{theirs}");
    assert_eq!((theirs["rows"].as_array().unwrap().len(), &theirs["rows"][0]["text"]), (1, &json!("Made a program key")));
    assert_eq!(lee.read(audit).await["total"], 5);
    app.finish().await;
}

#[tokio::test]
async fn merged_names_are_read_only_while_the_participant_is_connected() {
    let app = TestApp::new().await;
    let Team { ada, mut lee, games, .. } = team(&app).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    app.exec(&format!("INSERT INTO project_aliases (user_id, alias, canonical) VALUES ({}, 'ada/site', 'ada/tool')", ada.id)).await;
    let at = base(&games, id);
    assert_eq!(lee.read(&at).await["projects"], json!(["ada/tool"]));
    disconnect(&app, &games, &ada).await;
    assert_eq!(lee.read(&at).await["projects"], json!(["ada/site"]));
    app.finish().await;
}

#[tokio::test]
async fn a_second_look_nobody_could_give_is_not_asked_for() {
    let app = TestApp::new().await;
    let Team { ada, mut lee, rev, fin, games } = team(&app).await;
    leaves(&app, &rev).await;
    leaves(&app, &fin).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    assert_eq!(ok(&decide(&mut lee, &games, id, reject()).await)["status"], "rejected");
    let work = lee.read(&base(&games, id)).await;
    assert!(line(&work, ALONE).is_some(), "{}", work["history"]);
    app.finish().await;
}

#[tokio::test]
async fn a_waiting_second_look_outlives_the_people_who_could_give_it() {
    let app = TestApp::new().await;
    let Team { ada, mut lee, mut rev, mut fin, games } = team(&app).await;
    let first = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let other = submit(&app, &games, &ada, "g-2", "ada/tool", H).await;
    for id in [first, other] {
        assert_eq!(ok(&decide(&mut fin, &games, id, reject()).await)["status"], "second_look");
    }
    let at = base(&games, first);
    assert_eq!(fin.read(&at).await["can"]["second"], false);

    // The only other lead or final reviewer stops reviewing: the one who decided may finish it, and nobody else.
    app.exec(&format!("UPDATE program_members SET markers = '{{no_review}}' WHERE user_id = {}", lee.id)).await;
    assert_eq!((&fin.read(&at).await["can"]["second"], &rev.read(&at).await["can"]["second"]), (&json!(true), &json!(false)));
    assert_eq!(second(&mut rev, &games, first, true, "").await.status, StatusCode::FORBIDDEN);
    assert_eq!(second(&mut lee, &games, first, true, "").await.status, StatusCode::FORBIDDEN);
    assert_eq!(ok(&second(&mut fin, &games, first, true, "").await)["status"], "rejected");
    assert!(line(&fin.read(&at).await, ALONE).is_some());
    assert_eq!(app.count("SELECT count(*) FROM submission_decisions WHERE confirmed_by = $1", fin.id).await, 0);

    // The decider leaves too: any reviewer.
    leaves(&app, &fin).await;
    assert_eq!(rev.read(&base(&games, other)).await["can"]["second"], true);
    assert_eq!(ok(&second(&mut rev, &games, other, true, "").await)["status"], "rejected");
    app.finish().await;
}

#[tokio::test]
async fn the_proposer_takes_their_own_ban_proposal_back() {
    let app = TestApp::new().await;
    let Team { ada, mut lee, mut rev, mut fin, games } = team(&app).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let at = base(&games, id);
    ok(&decide(&mut rev, &games, id, proposal()).await);
    assert_eq!((&rev.read(&at).await["can"]["ban_drop"], &lee.read(&at).await["can"]["ban_drop"]), (&json!(true), &json!(false)));
    for p in [&mut lee, &mut fin] {
        assert_eq!(drop_ban(p, &games, id).await.status, StatusCode::FORBIDDEN, "{}", p.username);
    }
    assert_eq!(ok(&drop_ban(&mut rev, &games, id).await)["status"], "waiting");
    let seen = fin.read(&at).await;
    assert_eq!((&line(&seen, "Took back the ban proposal").unwrap()["by"], &seen["ban"]), (&json!("reviewer"), &Value::Null));
    assert_eq!(drop_ban(&mut rev, &games, id).await.status, StatusCode::CONFLICT);

    ok(&decide(&mut rev, &games, id, proposal()).await);
    ok(&api(&app, &games, &format!("{INTAKE}/{id}/withdraw"), Some(json!({}))).await);
    assert_eq!(ok(&drop_ban(&mut rev, &games, id).await)["status"], "withdrawn");
    assert_eq!(lee.read("/api/programs/games").await["counts"]["ban_proposed"], 0);
    app.finish().await;
}

#[tokio::test]
async fn an_appeal_is_answered_by_the_least_involved_person_there_is() {
    let app = TestApp::new().await;
    let Team { ada, mut lee, mut rev, mut fin, games } = team(&app).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let at = base(&games, id);
    ok(&decide(&mut rev, &games, id, reject()).await);
    ok(&second(&mut fin, &games, id, true, "").await);
    ok(&api(&app, &games, &format!("{INTAKE}/{id}/appeal"), Some(json!({ "text": "It is mine." }))).await);
    async fn may(p: &mut Person<'_>, at: &str) -> (bool, bool) {
        let work = p.read(at).await;
        (work["can"]["claim"].as_bool().unwrap(), work["can"]["decide"].as_bool().unwrap())
    }
    let (yes, no) = ((true, true), (false, false));
    assert_eq!((may(&mut lee, &at).await, may(&mut fin, &at).await, may(&mut rev, &at).await), (yes, no, no));
    leaves(&app, &lee).await;
    assert_eq!((may(&mut fin, &at).await, may(&mut rev, &at).await), (yes, no));
    assert_eq!(fin.write("/api/programs/games/next", json!({ "show": "appeal" })).await["id"], id);
    assert_eq!(rev.write("/api/programs/games/next", json!({ "show": "appeal" })).await["id"], Value::Null);
    leaves(&app, &fin).await;
    assert_eq!(may(&mut rev, &at).await, yes);
    assert_eq!(ok(&decide(&mut rev, &games, id, approve()).await)["status"], "approved");
    assert!(line(&rev.read(&at).await, INVOLVED).is_some());
    app.finish().await;
}

#[tokio::test]
async fn hours_count_once_a_submission_over_whole_utc_days() {
    let app = TestApp::new().await;
    let Team { ada, mut lee, mut rev, games, .. } = team(&app).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    ok(&decide(&mut rev, &games, id, json!({ "outcome": "approved", "approved_secs": 1800, "reasons": ["time_not_shown"], "message": "x" })).await);
    ok(&api(&app, &games, &format!("{INTAKE}/{id}/appeal"), Some(json!({ "text": "All of it." }))).await);
    ok(&decide(&mut lee, &games, id, approve()).await);
    let stats = lee.read("/api/programs/games/stats?days=7").await;
    assert_eq!((&stats["totals"]["approved_secs"], &stats["totals"]["claimed_secs"]), (&json!(3600), &json!(3600)));

    // The last second of the eighth day back is not in the seven days.
    app.exec(&format!("UPDATE submission_decisions SET decided_at = to_timestamp({}), confirmed_at = NULL", ago(7.0) + DAY - 1.0)).await;
    let stats = lee.read("/api/programs/games/stats?days=7").await;
    assert_eq!((&stats["by_day"], &stats["totals"]["approved"], &stats["totals"]["approved_secs"]), (&json!([]), &json!(0), &json!(0)));
    assert_eq!(stats["reviewers"].as_array().unwrap().iter().find(|r| r["username"] == "rev").unwrap()["approved"], 0);
    app.finish().await;
}

#[tokio::test]
async fn a_fraud_request_is_open_only_for_its_round() {
    let app = TestApp::new().await;
    let Team { ada, mut lee, mut rev, games, .. } = team(&app).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let at = base(&games, id);
    let ask = json!({ "ask": true, "note": "zebra ask" });
    rev.write(&format!("{at}/fraud"), ask.clone()).await;
    let row = lee.read("/api/programs/games/queue").await["rows"][0].clone();
    assert_eq!((&row["fraud"], &row["fraud_ask"]), (&json!("asked"), &json!({ "by": "rev", "note": "zebra ask" })));
    assert_eq!(rev.read("/api/programs/games/queue").await["rows"][0]["fraud_ask"]["by"], "rev");
    assert_eq!(lee.read("/api/programs/games").await["counts"]["fraud"], 1);

    ok(&decide(&mut rev, &games, id, json!({ "outcome": "changes", "reasons": ["readme_missing"], "message": "Add it." })).await);
    assert_eq!(lee.read("/api/programs/games").await["counts"]["fraud"], 0);
    let mut again = sent("ada", "g-1", "ada/site", H);
    again["title"] = json!("Again");
    ok(&api(&app, &games, INTAKE, Some(again)).await);
    let row = lee.read("/api/programs/games/queue").await["rows"][0].clone();
    assert_eq!((&row["fraud"], &row["fraud_ask"]), (&Value::Null, &Value::Null));
    assert_eq!(lee.read(&at).await["fraud"]["asked"], Value::Null);

    // A reopening closes it too.
    rev.write(&format!("{at}/fraud"), ask).await;
    ok(&decide(&mut rev, &games, id, approve()).await);
    ok(&second(&mut lee, &games, id, true, "").await);
    lee.write(&format!("{at}/reopen"), json!({ "reason": "x" })).await;
    assert_eq!(lee.read(&at).await["fraud"]["asked"], Value::Null);
    assert_eq!(lee.read("/api/programs/games").await["counts"]["fraud"], 0);
    assert_eq!(ok(&decide(&mut rev, &games, id, approve()).await)["status"], "approved");
    app.finish().await;
}

#[tokio::test]
async fn around_follows_the_list_as_filtered_and_rows_carry_the_proposal() {
    let app = TestApp::new().await;
    let Team { ada, mut lee, mut rev, games, .. } = team(&app).await;
    let first = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let next = submit(&app, &games, &ada, "g-2", "ada/tool", H).await;
    let at = base(&games, first);
    let around = lee.read(&format!("{at}?show=waiting&sort=newest")).await["around"].clone();
    assert_eq!(around, json!({ "prev": next, "next": null, "at": 2, "total": 2 }));
    for filter in ["q=g-1", "flag=held", "from=2000-01-01&to=2000-01-02"] {
        let around = lee.read(&format!("{at}?show=waiting&{filter}")).await["around"].clone();
        let expected = if filter == "q=g-1" { json!(1) } else { Value::Null };
        assert_eq!(around["total"], expected, "{filter}");
    }
    assert_eq!(lee.get(&format!("{at}?sort=nonsense")).await.status, StatusCode::BAD_REQUEST);

    ok(&decide(&mut rev, &games, first, proposal()).await);
    let row = lee.read("/api/programs/games/queue?show=ban_proposed").await["rows"][0].clone();
    assert!(row["ban"]["at_ms"].as_i64().unwrap() > 0);
    assert_eq!((&row["ban"]["by"], &row["ban"]["note"], &row["ban"]["days"]), (&json!("rev"), &json!("zebra ban note"), &json!(30)));
    app.finish().await;
}

#[tokio::test]
async fn a_second_more_than_the_most_is_the_most() {
    let app = TestApp::new().await;
    let Team { ada, mut rev, games, .. } = team(&app).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let with = |secs: i64| json!({ "outcome": "approved", "approved_secs": secs });
    assert_eq!(decide(&mut rev, &games, id, with(3602)).await.status, StatusCode::BAD_REQUEST);
    ok(&decide(&mut rev, &games, id, with(3601)).await);
    assert_eq!(app.count("SELECT approved_secs FROM submissions WHERE id = $1", id).await, 3600);
    app.finish().await;
}

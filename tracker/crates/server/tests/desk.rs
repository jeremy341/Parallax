//! What the review desk needs on top of review.md, as docs/review-desk.md has it. All data here is made up.

mod common;

use axum::http::StatusCode;
use common::review::*;
use common::TestApp;
use parallax_server::util::now;
use serde_json::{json, Value};

#[tokio::test]
async fn roles_and_markers_say_who_may_do_what() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let ada = person(&app, "Ada").await;
    let mut lee = person(&app, "Lee").await;
    let mut rev = person(&app, "Rev").await;
    let mut fin = person(&app, "Fin").await;
    let mut fay = person(&app, "Fay").await;
    let mut non = person(&app, "Non").await;
    let mut out = person(&app, "Out").await;
    let games = program(&app, "games").await;
    let tools = program(&app, "tools").await;
    member(&app, &games, &lee, "lead").await;
    member(&app, &games, &rev, "reviewer").await;
    member(&app, &games, &fin, "final").await;
    member(&app, &games, &fay, "fraud").await;
    member(&app, &games, &non, "lead").await;
    member(&app, &tools, &out, "lead").await;
    connect(&app, &games, &ada, ALL).await;
    counted(&app, &ada, "ada/site", ago(3.0), ago(3.0) + 3.0 * H).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let at = base(&games, id);

    // Only leads set markers, only the two there are, and only for members.
    let markers = "/api/programs/games/team/markers";
    let body = json!({ "username": "non", "markers": ["no_review"] });
    assert_eq!(rev.send(markers, body.clone()).await.status, StatusCode::FORBIDDEN);
    assert_eq!(fay.send(markers, body.clone()).await.status, StatusCode::FORBIDDEN);
    assert_eq!(out.send(markers, body.clone()).await.status, StatusCode::NOT_FOUND);
    assert_eq!(lee.send(markers, json!({ "username": "out", "markers": [] })).await.status, StatusCode::NOT_FOUND);
    assert_eq!(lee.send(markers, json!({ "username": "non", "markers": ["admin"] })).await.status, StatusCode::BAD_REQUEST);
    lee.write(markers, body).await;
    let team = lee.read("/api/programs/games/team").await;
    let found = team["members"].as_array().unwrap().iter().find(|m| m["username"] == "non").unwrap();
    assert_eq!((&found["markers"], &found["decided"], &found["last_ms"]), (&json!(["no_review"]), &json!(0), &Value::Null));

    let desk = lee.read("/api/programs/games").await;
    assert_eq!((&desk["slug"], &desk["name"], &desk["members"], &desk["second_look"]), (&json!("games"), &json!("GAMES"), &json!(5), &json!(true)));
    assert_eq!(desk["programs"], json!([{ "slug": "games", "name": "GAMES" }]));
    assert_eq!(desk["you"]["can"], json!({ "review": true, "final": true, "fraud": true, "lead": true }));
    assert_eq!(desk["counts"], json!({ "waiting": 1, "second_look": 0, "ban_proposed": 0, "fraud": 0, "appeal": 0, "mine": 0 }));
    assert_eq!(desk["guidelines"], json!({ "version": 0, "read": 0 }));
    for (p, can, counts) in [
        (&mut rev, json!({ "review": true, "final": false, "fraud": false, "lead": false }),
         json!({ "waiting": 1, "second_look": null, "ban_proposed": null, "fraud": null, "appeal": 0, "mine": 0 })),
        (&mut fin, json!({ "review": true, "final": true, "fraud": true, "lead": false }),
         json!({ "waiting": 1, "second_look": 0, "ban_proposed": null, "fraud": 0, "appeal": 0, "mine": 0 })),
        (&mut fay, json!({ "review": false, "final": false, "fraud": true, "lead": false }),
         json!({ "waiting": null, "second_look": null, "ban_proposed": null, "fraud": 0, "appeal": null, "mine": null })),
        (&mut non, json!({ "review": false, "final": false, "fraud": true, "lead": true }),
         json!({ "waiting": 1, "second_look": null, "ban_proposed": 0, "fraud": 0, "appeal": 0, "mine": 0 })),
    ] {
        let desk = p.read("/api/programs/games").await;
        assert_eq!((&desk["you"]["can"], &desk["counts"]), (&can, &counts), "{}", p.username);
    }
    assert_eq!(out.get("/api/programs/games").await.status, StatusCode::NOT_FOUND);
    assert_eq!(fay.get("/api/programs/games/queue").await.status, StatusCode::FORBIDDEN);
    assert_eq!(rev.get("/api/programs/games/queue?show=second_look").await.status, StatusCode::FORBIDDEN);

    // Without the right to review nothing is claimed or decided; the rest stays.
    for p in [&mut fay, &mut non] {
        let work = p.read(&at).await;
        assert_eq!((&work["can"]["claim"], &work["can"]["decide"]), (&json!(false), &json!(false)), "{}", p.username);
        assert_eq!(p.send(&format!("{at}/claim"), json!({})).await.status, StatusCode::FORBIDDEN);
        assert_eq!(p.send("/api/programs/games/next", json!({})).await.status, StatusCode::FORBIDDEN);
        assert_eq!(decide(p, &games, id, approve()).await.status, StatusCode::FORBIDDEN);
        assert_eq!(p.send(&format!("{at}/recheck"), json!({})).await.status, StatusCode::FORBIDDEN);
        p.write(&format!("{at}/notes"), json!({ "body": "A note." })).await;
    }

    // A second look is a lead's or a final reviewer's, and not the one who decided first.
    assert_eq!(ok(&decide(&mut fin, &games, id, reject()).await)["status"], "second_look");
    for p in [&mut rev, &mut non, &mut fay] {
        assert_eq!(second(p, &games, id, true, "").await.status, StatusCode::FORBIDDEN, "{}", p.username);
        assert_eq!(p.read(&at).await["can"]["second"], false);
    }
    assert_eq!(second(&mut fin, &games, id, true, "").await.status, StatusCode::FORBIDDEN, "their own");
    assert_eq!(lee.read(&at).await["can"]["second"], true);
    assert_eq!(ok(&second(&mut lee, &games, id, true, "").await)["status"], "rejected");

    // A fraud reviewer can be invited, and markers that take reviewing away release what was claimed.
    let url = lee.write("/api/programs/games/team/invite", json!({ "role": "fraud" })).await["url"].as_str().unwrap().to_string();
    let code = url.strip_prefix(&format!("{}/review/join/", app.st.config.public_url)).unwrap().to_string();
    out.write(&format!("/api/programs/invites/{code}"), json!({})).await;
    assert_eq!(out.read("/api/programs/games").await["you"]["role"], "fraud");
    let other = submit(&app, &games, &ada, "g-2", "ada/site", H).await;
    rev.write(&format!("{}/claim", base(&games, other)), json!({})).await;
    lee.write(markers, json!({ "username": "rev", "markers": ["no_review"] })).await;
    assert_eq!(app.count("SELECT count(*) FROM submissions WHERE claimed_by = $1", rev.id).await, 0);
    app.finish().await;
}

#[tokio::test]
async fn a_second_look_with_nobody_left_for_it_is_found_by_the_others() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let Team { ada, mut rev, games, .. } = team(&app).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    assert_eq!(ok(&decide(&mut rev, &games, id, reject()).await)["status"], "second_look");
    assert_eq!(rev.send("/api/programs/games/next", json!({ "show": "second_look" })).await.status, StatusCode::FORBIDDEN);
    let c = app.st.pool.get().await.unwrap();
    c.execute("UPDATE program_members SET markers = '{no_review}' WHERE program_id = (SELECT id FROM programs WHERE slug = 'games') AND user_id <> $1 AND role <> 'fraud'", &[&rev.id])
        .await
        .unwrap();
    assert_eq!(rev.read("/api/programs/games").await["counts"]["second_look"], 1);
    assert_eq!(rev.read("/api/programs/games/queue?show=second_look").await["rows"][0]["id"], id);
    assert_eq!(rev.write("/api/programs/games/next", json!({ "show": "second_look" })).await["id"], id);
    assert_eq!(ok(&second(&mut rev, &games, id, true, "").await)["status"], "rejected");
    // With nothing left behind the list closes again.
    assert_eq!(rev.read("/api/programs/games").await["counts"]["second_look"], Value::Null);
    app.finish().await;
}

/// Two leads, a reviewer, a final reviewer and a fraud reviewer of `games`, a lead of `tools`, and Ada connected to both.
struct Team<'a> {
    ada: Person<'a>,
    lee: Person<'a>,
    lou: Person<'a>,
    rev: Person<'a>,
    fin: Person<'a>,
    fay: Person<'a>,
    out: Person<'a>,
    games: Program,
    tools: Program,
}

async fn team(app: &TestApp) -> Team<'_> {
    let ada = person(app, "Ada").await;
    let lee = person(app, "Lee").await;
    let lou = person(app, "Lou").await;
    let rev = person(app, "Rev").await;
    let fin = person(app, "Fin").await;
    let fay = person(app, "Fay").await;
    let out = person(app, "Out").await;
    let games = program(app, "games").await;
    let tools = program(app, "tools").await;
    for (p, role) in [(&lee, "lead"), (&lou, "lead"), (&rev, "reviewer"), (&fin, "final"), (&fay, "fraud")] {
        member(app, &games, p, role).await;
    }
    member(app, &tools, &out, "lead").await;
    connect(app, &games, &ada, ALL).await;
    connect(app, &tools, &ada, ALL).await;
    for (n, project) in [(3.0, "ada/site"), (4.0, "ada/tool"), (5.0, "ada/game")] {
        counted(app, &ada, project, ago(n), ago(n) + 3.0 * H).await;
    }
    Team { ada, lee, lou, rev, fin, fay, out, games, tools }
}

fn proposal() -> Value {
    json!({ "outcome": "ban", "days": 30, "message": "You sent time that is not yours.", "note": "zebra ban note" })
}

async fn answer(p: &mut Person<'_>, program: &Program, id: i64, confirm: bool) -> common::Resp {
    let at = base(program, id);
    let version = p.read(&at).await["version"].clone();
    p.send(&format!("{at}/ban"), json!({ "confirm": confirm, "note": "zebra confirm note", "version": version })).await
}

fn flags(work: &Value, names: &[&str]) -> Vec<bool> {
    names.iter().map(|n| work["can"][*n].as_bool().unwrap()).collect()
}

#[tokio::test]
async fn a_held_submission_waits_and_a_fraud_review_only_adds_a_second_look() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let Team { mut ada, mut lee, mut rev, mut fin, mut fay, mut out, games, tools, .. } = team(&app).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let theirs = submit(&app, &tools, &ada, "t-1", "ada/tool", H).await;
    let at = base(&games, id);

    let reason = json!({ "reason": "zebra hold reason" });
    let hold = format!("{at}/hold");
    assert_eq!(fay.send(&hold, reason.clone()).await.status, StatusCode::FORBIDDEN);
    assert_eq!(out.send(&hold, reason.clone()).await.status, StatusCode::NOT_FOUND);
    for path in ["hold", "unhold", "fraud", "ban"] {
        let body = json!({ "reason": "x", "ask": true, "note": "x", "confirm": true, "version": 1 });
        let res = lee.send(&format!("{}/{path}", base(&games, theirs)), body).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{path}: {}", res.body);
    }
    rev.write(&format!("{at}/claim"), json!({})).await;
    rev.write(&hold, reason.clone()).await;
    assert_eq!(rev.send(&hold, reason.clone()).await.status, StatusCode::CONFLICT);
    let work = fin.read(&at).await;
    assert_eq!((&work["hold"]["by"], &work["hold"]["mine"], &work["claim"]), (&json!("rev"), &json!(false), &Value::Null));
    assert_eq!(flags(&work, &["claim", "decide", "hold", "unhold", "ban_propose"]), [false, false, false, false, false]);
    for res in [decide(&mut fin, &games, id, approve()).await, fin.send(&format!("{at}/claim"), json!({})).await,
                decide(&mut fin, &games, id, proposal()).await] {
        assert_eq!((res.status, res.json()["code"].as_str()), (StatusCode::CONFLICT, Some("held")), "{}", res.body);
    }
    assert_eq!(fin.write("/api/programs/games/next", json!({})).await["id"], Value::Null);
    assert_eq!(lee.read("/api/programs/games/queue").await["rows"][0]["held"], true);
    assert_eq!(fin.send(&format!("{at}/unhold"), json!({})).await.status, StatusCode::FORBIDDEN);
    rev.write(&format!("{at}/unhold"), json!({})).await;
    rev.write(&hold, reason.clone()).await;
    lee.write(&format!("{at}/unhold"), json!({})).await;

    // Who may ask and who may score.
    let fraud = format!("{at}/fraud");
    assert_eq!(fay.send(&fraud, json!({ "ask": true, "note": "x" })).await.status, StatusCode::FORBIDDEN);
    assert_eq!(rev.send(&fraud, json!({ "score": 80, "note": "x" })).await.status, StatusCode::FORBIDDEN);
    assert_eq!(out.send(&fraud, json!({ "score": 80, "note": "x" })).await.status, StatusCode::NOT_FOUND);
    for bad in [json!({ "score": 101, "note": "x" }), json!({ "score": -1, "note": "x" }), json!({ "ask": true, "note": "" }),
                json!({ "ask": true, "score": 5, "note": "x" })] {
        assert_eq!(fay.send(&fraud, bad.clone()).await.status, StatusCode::BAD_REQUEST, "{bad}");
    }
    rev.write(&fraud, json!({ "ask": true, "note": "zebra ask" })).await;
    let work = rev.read(&at).await;
    assert_eq!((&work["fraud"]["asked"]["note"], &work["fraud"]["scores"], &work["fraud"]), 
               (&json!("zebra ask"), &json!([]), &json!({ "asked": work["fraud"]["asked"], "scores": [] })));
    assert_eq!(fay.read("/api/programs/games/queue?show=fraud").await["rows"][0]["fraud"], "asked");
    fay.write(&fraud, json!({ "score": 80, "note": "zebra score note" })).await;
    let work = fin.read(&at).await;
    assert_eq!((&work["fraud"]["asked"], &work["fraud"]["scores"][0]["score"], &work["fraud"]["scores"][0]["by"]),
               (&Value::Null, &json!(80), &json!("fay")));
    assert_eq!(fin.read("/api/programs/games/queue").await["rows"][0]["fraud"], "scored");
    let seen = rev.get(&at).await.body;
    assert!(rev.read(&at).await["fraud"].is_null() && !seen.contains("zebra score") && !seen.contains("zebra ask"), "{seen}");
    assert_eq!(rev.read("/api/programs/games/queue").await["rows"][0]["fraud"], Value::Null);
    // Nobody holds, asks about or scores their own.
    member(&app, &games, &ada, "lead").await;
    for (path, body) in [("hold", reason), ("fraud", json!({ "score": 0, "note": "x" }))] {
        assert_eq!(ada.send(&format!("{at}/{path}"), body).await.status, StatusCode::NOT_FOUND, "{path}");
    }

    // With the program's second look off, an open request still holds an approval for one, and a rejection is not held.
    app.exec("UPDATE programs SET second_look = FALSE").await;
    rev.write(&fraud, json!({ "ask": true, "note": "again" })).await;
    assert_eq!(ok(&decide(&mut rev, &games, id, approve()).await)["status"], "second_look");
    assert_eq!(lee.read("/api/programs/games/queue?show=second_look").await["rows"][0]["first_by"], "rev");
    assert_eq!(ok(&second(&mut lee, &games, id, true, "").await)["status"], "approved");
    for res in [api(&app, &games, &format!("{INTAKE}/{id}"), None).await, ada.get("/api/app/apps/reviews").await,
                ada.get("/settings/export").await] {
        assert!(!res.body.contains("zebra") && !res.body.contains("fraud"), "{}", res.body);
    }
    assert_eq!(app.count("SELECT count(*) FROM program_events WHERE text LIKE '%hold%' AND actor_id = $1", rev.id).await, 3);
    app.finish().await;
}

#[tokio::test]
async fn a_ban_takes_a_second_lead_and_reaches_one_program_only() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let Team { mut ada, mut lee, mut lou, mut rev, mut fin, mut fay, mut out, games, tools } = team(&app).await;
    app.exec(&format!(
        "INSERT INTO webhook_endpoints (program_id, url, host, events, secret)
         SELECT id, 'https://hooks.example.com/x', 'hooks.example.com', ARRAY['submission.decided'], 'whsec_x' FROM programs WHERE slug = '{}'",
        games.slug
    ))
    .await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let other = submit(&app, &games, &ada, "g-2", "ada/tool", H).await;
    let at = base(&games, id);

    assert_eq!(decide(&mut fay, &games, id, proposal()).await.status, StatusCode::FORBIDDEN);
    assert_eq!(out.send(&format!("{at}/decision"), json!({ "outcome": "ban", "version": 1 })).await.status, StatusCode::NOT_FOUND);
    for (field, value) in [("message", json!("")), ("note", json!("")), ("days", json!(0))] {
        let mut bad = proposal();
        bad[field] = value;
        assert_eq!(decide(&mut rev, &games, id, bad).await.status, StatusCode::BAD_REQUEST, "{field}");
    }
    assert_eq!(ok(&decide(&mut lee, &games, id, proposal()).await)["status"], "ban_proposed");
    let seen = api(&app, &games, &format!("{INTAKE}/{id}"), None).await;
    assert_eq!((seen.json()["status"].as_str(), &seen.json()["decision"]), (Some("waiting"), &Value::Null));
    for res in [seen, ada.get("/api/app/apps/reviews").await, ada.get("/settings/export").await] {
        assert!(!res.body.contains("zebra") && !res.body.contains("ban_proposed") && !res.body.contains("not yours"), "{}", res.body);
    }
    assert_eq!(app.count("SELECT count(*) FROM webhook_deliveries WHERE $1::bigint = 0", 0).await, 0);
    assert_eq!(api(&app, &games, INTAKE, Some(sent("ada", "g-1", "ada/site", H))).await.status, StatusCode::OK, "a repeat");
    let work = lou.read(&at).await;
    assert_eq!((&work["ban"]["by"], &work["ban"]["days"], &work["ban"]["note"]), (&json!("lee"), &json!(30), &json!("zebra ban note")));
    assert_eq!(flags(&work, &["ban_decide", "decide", "claim"]), [true, false, false]);
    assert_eq!(lou.read("/api/programs/games").await["counts"]["ban_proposed"], 1);
    let row = |queue: Value| queue["rows"].as_array().unwrap().iter().find(|r| r["id"] == id).unwrap().clone();
    let proposed = row(lou.read("/api/programs/games/queue?show=ban_proposed").await);
    assert_eq!((&proposed["ban"], &proposed["decided"]),
               (&json!({ "by": "lee", "message": "You sent time that is not yours.", "note": "zebra ban note", "days": 30,
                        "at_ms": proposed["ban"]["at_ms"] }), &Value::Null));

    // Not the proposer, not a reviewer, not another program.
    for p in [&mut lee, &mut rev, &mut fin, &mut fay] {
        assert_eq!(answer(p, &games, id, true).await.status, StatusCode::FORBIDDEN, "{}", p.username);
    }
    assert_eq!(out.send(&format!("{at}/ban"), json!({ "confirm": true, "note": "x", "version": 2 })).await.status, StatusCode::NOT_FOUND);
    assert_eq!(ok(&answer(&mut lou, &games, id, false).await)["status"], "waiting");
    assert_eq!(app.count("SELECT count(*) FROM program_bans WHERE user_id = $1", ada.id).await, 0);

    ok(&decide(&mut rev, &games, id, proposal()).await);
    // Confirming and overturning at once: one of them wins.
    let version = lou.read(&at).await["version"].clone();
    let body = |confirm: bool| json!({ "confirm": confirm, "note": "zebra confirm note", "version": version });
    let ban = format!("{at}/ban");
    let (a, b) = tokio::join!(lee.send(&ban, body(true)), lou.send(&ban, body(true)));
    let mut statuses = [a.status, b.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::CONFLICT], "{} {}", a.body, b.body);
    assert_eq!(app.count("SELECT count(*) FROM program_bans WHERE user_id = $1", ada.id).await, 1);

    let res = api(&app, &games, &format!("{INTAKE}/{id}"), None).await;
    assert!(!res.body.contains("zebra") && !res.body.contains("\"ban\""), "{}", res.body);
    let made = res.json();
    assert_eq!((&made["status"], &made["decision"]["outcome"], &made["decision"]["reasons"][0]["code"]),
               (&json!("rejected"), &json!("rejected"), &json!("banned")));
    let c = app.st.pool.get().await.unwrap();
    let hooked: Value = c.query_one("SELECT payload FROM webhook_deliveries", &[]).await.unwrap().get(0);
    drop(c);
    assert_eq!(hooked["data"]["decision"]["outcome"], "rejected");
    assert!(!hooked.to_string().contains("zebra"));
    let mine = ada.get("/api/app/apps/reviews").await;
    assert!(!mine.body.contains("zebra"), "{}", mine.body);
    let rows = mine.json()["reviews"].clone();
    let banned = rows.as_array().unwrap().iter().find(|r| r["status"] == "rejected").unwrap();
    assert_eq!((&banned["ban"]["message"], &banned["decision"]["reasons"][0]["text"]),
               (&json!("You sent time that is not yours."), &json!("Banned from this program only")));
    let export = ada.get("/settings/export").await;
    assert!(!export.body.contains("zebra"), "{}", export.body);
    assert_eq!(export.json()["program_bans"][0]["program"], "GAMES");

    // This program refuses what is new and approves nothing that waits; the account and other programs are as before.
    for body in [sent("ada", "g-3", "ada/game", H), sent("ada", "g-1", "ada/site", H)] {
        let res = api(&app, &games, INTAKE, Some(body)).await;
        assert_eq!((res.status, res.json()["error"].as_str(), res.json()["code"].as_str()),
                   (StatusCode::FORBIDDEN, Some("banned"), Some("banned")), "{}", res.body);
    }
    let res = decide(&mut rev, &games, other, approve()).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);
    assert_eq!(decide(&mut rev, &games, other, proposal()).await.status, StatusCode::CONFLICT);
    assert_eq!(rev.read(&base(&games, other)).await["banned"], true);
    let theirs = submit(&app, &tools, &ada, "t-1", "ada/game", H).await;
    assert_eq!(out.read(&base(&tools, theirs)).await["banned"], false);
    assert_eq!(ok(&decide(&mut out, &tools, theirs, approve()).await)["status"], "approved");
    assert_eq!(app.count("SELECT count(*) FROM users WHERE id = $1 AND trust <> 'banned'", ada.id).await, 1);
    assert_eq!(app.count("SELECT count(*) FROM app_grants WHERE user_id = $1 AND revoked_at IS NULL", ada.id).await, 2);

    // An appeal is answered as usual, and approving it lifts nothing.
    ok(&api(&app, &games, &format!("{INTAKE}/{id}/appeal"), Some(json!({ "text": "It is mine." }))).await);
    assert_eq!(ok(&decide(&mut fin, &games, id, approve()).await)["status"], "approved");
    assert_eq!(api(&app, &games, INTAKE, Some(sent("ada", "g-3", "ada/game", H))).await.status, StatusCode::FORBIDDEN);

    let list = lee.read("/api/programs/games/bans").await;
    let row = &list["rows"][0];
    assert_eq!((&row["username"], &row["proposed_by"], &row["lifted"], &row["submission_id"]),
               (&json!("ada"), &json!("rev"), &Value::Null, &json!(id)));
    assert!(row["until_ms"].as_i64().unwrap() > row["at_ms"].as_i64().unwrap());
    let lift = json!({ "id": row["id"], "reason": "A mistake." });
    for p in [&mut rev, &mut fin, &mut fay] {
        assert_eq!(p.get("/api/programs/games/bans").await.status, StatusCode::FORBIDDEN);
        assert_eq!(p.send("/api/programs/games/bans/lift", lift.clone()).await.status, StatusCode::FORBIDDEN);
    }
    assert_eq!(out.get("/api/programs/games/bans").await.status, StatusCode::NOT_FOUND);
    assert_eq!(out.send("/api/programs/games/bans/lift", lift.clone()).await.status, StatusCode::NOT_FOUND);
    assert_eq!(out.send("/api/programs/tools/bans/lift", lift.clone()).await.status, StatusCode::NOT_FOUND);
    assert_eq!(out.read("/api/programs/tools/bans").await["rows"], json!([]));
    lee.write("/api/programs/games/bans/lift", lift.clone()).await;
    assert_eq!(lee.send("/api/programs/games/bans/lift", lift).await.status, StatusCode::NOT_FOUND);
    assert_eq!(lee.read("/api/programs/games/bans").await["rows"][0]["lifted"]["reason"], "A mistake.");
    submit(&app, &games, &ada, "g-3", "ada/game", H).await;
    assert_eq!(ok(&decide(&mut rev, &games, other, approve()).await)["status"], "approved");
    app.finish().await;
}

#[tokio::test]
async fn a_program_cannot_drop_a_proposed_ban_by_withdrawing() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let Team { ada, mut lee, mut lou, mut rev, mut fin, games, .. } = team(&app).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let at = base(&games, id);
    ok(&decide(&mut rev, &games, id, proposal()).await);

    // Only leads and the proposer read what is proposed and by whom.
    let history = |work: &Value| work["history"].as_array().unwrap().iter().find(|e| e["text"] == "Proposed a ban").unwrap().clone();
    for (p, sees) in [(&mut lee, true), (&mut rev, true), (&mut fin, false)] {
        let work = p.read(&at).await;
        assert_eq!(work["ban"].is_object(), sees, "{}", p.username);
        assert_eq!(history(&work)["detail"] == "zebra ban note", sees, "{}", p.username);
        assert_eq!(history(&work)["by"] == "rev", sees, "{}", p.username);
    }

    // The program takes it back, again too, and it reads as withdrawn. The proposal stays for a lead.
    let withdraw = format!("{INTAKE}/{id}/withdraw");
    for _ in 0..2 {
        assert_eq!(ok(&api(&app, &games, &withdraw, Some(json!({}))).await)["status"], "withdrawn");
    }
    let res = api(&app, &games, INTAKE, Some(sent("ada", "g-1", "ada/site", H))).await;
    assert_eq!((res.status, res.json()["code"].as_str()), (StatusCode::CONFLICT, Some("busy")), "{}", res.body);
    assert_eq!(lou.read("/api/programs/games").await["counts"]["ban_proposed"], 1);
    assert_eq!(lou.read("/api/programs/games/queue?show=done").await["total"], 0);
    let work = lou.read(&format!("{at}?show=ban_proposed")).await;
    assert_eq!((&work["status"], &work["can"]["ban_decide"], &work["around"]["total"]), (&json!("withdrawn"), &json!(true), &json!(1)));

    // Overturned, it stays withdrawn and can be sent again.
    assert_eq!(ok(&answer(&mut lou, &games, id, false).await)["status"], "withdrawn");
    assert_eq!(lou.read("/api/programs/games").await["counts"]["ban_proposed"], 0);
    submit(&app, &games, &ada, "g-1", "ada/site", H).await;

    // Confirmed after a withdrawal, the ban stands.
    ok(&decide(&mut rev, &games, id, proposal()).await);
    ok(&api(&app, &games, &withdraw, Some(json!({}))).await);
    assert_eq!(ok(&answer(&mut lee, &games, id, true).await)["status"], "rejected");
    assert_eq!(app.count("SELECT count(*) FROM program_bans WHERE user_id = $1", ada.id).await, 1);
    let res = api(&app, &games, INTAKE, Some(sent("ada", "g-2", "ada/tool", H))).await;
    assert_eq!(res.json()["code"], "banned", "{}", res.body);
    app.finish().await;
}

#[tokio::test]
async fn questions_guidelines_and_replies_are_the_programs_and_each_members_own() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let Team { mut ada, mut lee, mut rev, mut fin, mut fay, mut out, games, .. } = team(&app).await;
    let id = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let at = base(&games, id);
    let program = "/api/programs/games";

    // Only a lead writes questions; an id of elsewhere is not there.
    let fields = format!("{program}/fields");
    let list = json!({ "fields": [
        { "id": "", "label": "Ran the demo", "help": "", "kind": "checkbox", "options": [], "required": true, "archived": false },
        { "id": "", "label": "Quality", "help": "zebra help", "kind": "select", "options": ["low", "high"], "required": false, "archived": false },
    ] });
    for p in [&mut rev, &mut fin, &mut fay] {
        assert_eq!(p.send(&fields, list.clone()).await.status, StatusCode::FORBIDDEN, "{}", p.username);
    }
    assert_eq!(out.send(&fields, list.clone()).await.status, StatusCode::NOT_FOUND);
    lee.write(&fields, list).await;
    let saved = lee.read(&format!("{program}/settings")).await["fields"].clone();
    let (demo, quality) = (saved[0]["id"].as_str().unwrap().to_string(), saved[1]["id"].as_str().unwrap().to_string());
    let res = out.send("/api/programs/tools/fields", json!({ "fields": [{ "id": demo, "label": "x", "kind": "text" }] })).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.body);
    let eleven: Vec<Value> = (0..21).map(|n| json!({ "label": format!("q{n}"), "kind": "text" })).collect();
    for bad in [json!(eleven), json!([{ "label": "x", "kind": "date" }]), json!([{ "label": "x", "kind": "select", "options": ["one"] }]),
                json!([{ "label": "", "kind": "text" }])] {
        assert_eq!(lee.send(&fields, json!({ "fields": bad })).await.status, StatusCode::BAD_REQUEST);
    }

    // Guidelines: empty gates nobody, the first words and "read again" do.
    let guidelines = format!("{program}/guidelines");
    let words = |text: &str, again: bool| json!({ "text": text, "read_again": again });
    assert_eq!(rev.send(&guidelines, words("x", false)).await.status, StatusCode::FORBIDDEN);
    assert_eq!(out.send(&guidelines, words("x", false)).await.status, StatusCode::NOT_FOUND);
    assert_eq!(out.get(&guidelines).await.status, StatusCode::NOT_FOUND);
    lee.write(&guidelines, words("# Be kind", false)).await;
    assert_eq!(rev.read(&guidelines).await, json!({ "text": "# Be kind", "version": 1, "read": 0 }));
    assert_eq!(rev.read(&at).await["can"]["claim"], false);
    let proposed = json!({ "outcome": "ban", "message": "m", "note": "n" });
    for res in [rev.send(&format!("{at}/claim"), json!({})).await, decide(&mut rev, &games, id, approve()).await,
                decide(&mut rev, &games, id, proposed).await, rev.send(&format!("{program}/next"), json!({})).await] {
        assert_eq!((res.status, res.json()["code"].as_str()), (StatusCode::CONFLICT, Some("guidelines")), "{}", res.body);
    }
    let read = format!("{guidelines}/read");
    assert_eq!(rev.send(&read, json!({ "version": 2 })).await.status, StatusCode::CONFLICT);
    rev.write(&read, json!({ "version": 1 })).await;
    assert_eq!(rev.read(&at).await["can"]["claim"], true);
    lee.write(&guidelines, words("# Be kind.", false)).await;
    assert_eq!(rev.read(&at).await["can"]["claim"], true);
    lee.write(&guidelines, words("# Be strict", true)).await;
    assert_eq!(rev.read(program).await["guidelines"], json!({ "version": 2, "read": 1 }));
    rev.write(&read, json!({ "version": 2 })).await;

    // Replies of one's own are seen by nobody else.
    let mine = format!("{program}/replies/mine");
    assert_eq!(out.send(&mine, json!({ "replies": [] })).await.status, StatusCode::NOT_FOUND);
    assert_eq!(out.get(&format!("{program}/replies")).await.status, StatusCode::NOT_FOUND);
    let many: Vec<Value> = (0..21).map(|n| json!({ "name": format!("r{n}"), "text": "x" })).collect();
    assert_eq!(rev.send(&mine, json!({ "replies": many })).await.status, StatusCode::BAD_REQUEST);
    rev.write(&mine, json!({ "replies": [{ "name": "thanks", "text": "zebra reply" }] })).await;
    fay.write(&mine, json!({ "replies": [] })).await;
    assert_eq!(rev.read(&format!("{program}/replies")).await["mine"][0]["text"], "zebra reply");
    assert_eq!(rev.read(&at).await["my_replies"][0]["name"], "thanks");
    for path in [format!("{program}/replies"), at.clone(), format!("{program}/audit"), format!("{program}/team")] {
        assert!(!lee.get(&path).await.body.contains("zebra reply"), "{path}");
    }

    // A required question is answered to approve, and answers stay with the team.
    let gates = lee.send(&format!("{at}/claim"), json!({})).await;
    assert_eq!(gates.json()["code"], "guidelines", "the lead reads them too");
    let with = |answers: Value| json!({ "outcome": "approved", "answers": answers, "opened": { "repo": true, "demo": false, "secs": 90 } });
    for bad in [json!({}), json!({ demo.clone(): false }), json!({ demo.clone(): "yes" }), json!({ demo.clone(): true, quality.clone(): "best" })] {
        assert_eq!(decide(&mut rev, &games, id, with(bad.clone())).await.status, StatusCode::BAD_REQUEST, "{bad}");
    }
    let res = decide(&mut rev, &games, id, with(json!({ "f0000000000000000": true }))).await;
    assert_eq!((res.status, res.json()["code"].as_str()), (StatusCode::CONFLICT, Some("changed")), "{}", res.body);
    ok(&decide(&mut rev, &games, id, with(json!({ demo.clone(): true, quality.clone(): "high" }))).await);
    let answered = rev.read(&at).await;
    assert_eq!(answered["decision"]["answers"][1], json!({ "id": quality, "label": "Quality", "value": "high" }));
    assert_eq!(answered["first_answers"], answered["decision"]["answers"]);
    assert_eq!(answered["fields"].as_array().unwrap().len(), 2);
    for res in [api(&app, &games, &format!("{INTAKE}/{id}"), None).await, ada.get("/api/app/apps/reviews").await,
                ada.get("/settings/export").await] {
        assert!(!res.body.contains("Quality") && !res.body.contains("Ran the demo") && !res.body.contains("answers"), "{}", res.body);
    }

    // A question left out is archived, keeps its answers and is not asked.
    lee.write(&fields, json!({ "fields": [{ "id": quality, "label": "How good", "kind": "text" }] })).await;
    let after = rev.read(&at).await;
    assert_eq!((after["fields"].as_array().unwrap().len(), &after["decision"]["answers"][1]["label"]), (1, &json!("Quality")));
    assert_eq!(lee.read(&format!("{program}/settings")).await["fields"][1]["archived"], true);
    app.finish().await;
}

fn listed(queue: &Value) -> Vec<i64> {
    queue["rows"].as_array().unwrap().iter().map(|r| r["id"].as_i64().unwrap()).collect()
}

#[tokio::test]
async fn the_queue_filters_and_pages_and_the_records_are_each_programs_own() {
    let app = TestApp::new().await;
    let _ = app.st.second_roll.set(|| 1);
    let Team { ada, mut lee, mut lou, mut rev, mut fay, mut out, games, tools, .. } = team(&app).await;
    let first = submit(&app, &games, &ada, "g-1", "ada/site", H).await;
    let second_one = submit(&app, &games, &ada, "g-2", "ada/tool", 2.0 * H).await;
    let third = submit(&app, &games, &ada, "g-3", "ada/game", 90.0 * 60.0).await;
    let theirs = submit(&app, &tools, &ada, "t-1", "ada/site", H).await;
    let q = "/api/programs/games/queue";
    for (query, want) in [("", vec![first, second_one, third]), ("?sort=newest", vec![third, second_one, first]),
                          ("?sort=hours", vec![second_one, third, first]), ("?flag=held", vec![]), ("?q=g-2", vec![second_one]),
                          ("?from=2020-01-01&to=2020-12-31", vec![])] {
        assert_eq!(listed(&rev.read(&format!("{q}{query}")).await), want, "{query}");
    }
    let today = date(now());
    let page = rev.read(&format!("{q}?from={today}&to={today}&size=2&page=2")).await;
    assert_eq!((listed(&page), &page["total"], &page["page"], &page["size"]), (vec![third], &json!(3), &json!(2), &json!(2)));
    assert!(page["oldest_ms"].as_i64().unwrap() > 0);
    assert_eq!(rev.read(&format!("{q}?size=2&page=9")).await["page"], 2);
    assert_eq!(rev.read(q).await["size"], 15);
    assert_eq!(rev.read(&format!("{q}?size=1000")).await["size"], 100);
    for bad in ["?sort=x", "?flag=x", "?from=x", "?show=x"] {
        assert_eq!(rev.get(&format!("{q}{bad}")).await.status, StatusCode::BAD_REQUEST, "{bad}");
    }
    let around = rev.read(&base(&games, second_one)).await["around"].clone();
    assert_eq!(around, json!({ "prev": first, "next": third, "at": 2, "total": 3 }));
    assert_eq!(rev.read(&format!("{}?show=done", base(&games, second_one))).await["around"], Value::Null);
    rev.write(&format!("{}/hold", base(&games, third)), json!({ "reason": "x" })).await;
    rev.write(&format!("{}/fraud", base(&games, first)), json!({ "ask": true, "note": "x" })).await;
    assert_eq!(listed(&rev.read(&format!("{q}?flag=held")).await), [third]);
    assert_eq!(listed(&rev.read(&format!("{q}?flag=fraud")).await), [first]);
    fay.write(&format!("{}/fraud", base(&games, first)), json!({ "score": 10, "note": "zebra" })).await;
    assert_eq!(listed(&rev.read(&format!("{q}?flag=fraud")).await), [0i64; 0], "scores are not theirs to filter by");
    assert_eq!(listed(&lee.read(&format!("{q}?flag=fraud")).await), [first]);
    let row = |queue: Value| queue["rows"][0].clone();
    let seen = row(lee.read(&format!("{q}?flag=fraud")).await);
    assert_eq!((&seen["fraud_score"], &seen["fraud_note"], &seen["decided"]), (&json!(10), &json!("zebra"), &Value::Null));
    let unseen = row(rev.read(q).await);
    assert_eq!((&unseen["id"], &unseen["fraud_score"], &unseen["fraud_note"]), (&json!(first), &Value::Null, &Value::Null));

    // The log: a lead reads everyone's, others their own.
    let opened = json!({ "repo": true, "demo": true, "secs": 120 });
    ok(&decide(&mut rev, &games, first, json!({ "outcome": "approved", "opened": opened })).await);
    ok(&decide(&mut lee, &games, second_one, json!({ "outcome": "changes", "reasons": ["readme_missing"], "message": "Add it." })).await);
    ok(&decide(&mut out, &tools, theirs, approve()).await);
    let done = rev.read(&format!("{q}?show=done&q=g-2")).await["rows"][0]["decided"].clone();
    assert_eq!((&done["by"], &done["outcome"], &done["approved_secs"]), (&json!("lee"), &json!("changes"), &Value::Null));
    assert!(done["at_ms"].as_i64().unwrap() > 0);
    let log = "/api/programs/games/log";
    let all = lee.read(log).await;
    assert_eq!((&all["total"], &all["rows"][0]["reviewer"], &all["rows"][1]["opened"]), (&json!(2), &json!("lee"), &opened));
    assert_eq!(all["reviewers"].as_array().unwrap().len(), 4);
    let own = rev.read(&format!("{log}?reviewer=lee")).await;
    assert_eq!(own["total"], 0);
    let own = rev.read(log).await;
    assert_eq!((&own["total"], &own["rows"][0]["submission_id"], &own["reviewers"]), (&json!(1), &json!(first), &json!([{ "username": "rev", "name": own["reviewers"][0]["name"] }])));
    for (query, total) in [("outcome=changes", 1), ("reviewer=rev", 1), ("q=ada", 2), ("q=nothing", 0), ("size=1&page=2", 2)] {
        assert_eq!(lee.read(&format!("{log}?{query}")).await["total"], total, "{query}");
    }

    let stats = "/api/programs/games/stats";
    let all = lee.read(&format!("{stats}?days=7")).await;
    assert_eq!((&all["totals"]["approved"], &all["totals"]["changes"], &all["totals"]["waiting"], &all["totals"]["approved_secs"],
                &all["totals"]["claimed_secs"]), (&json!(1), &json!(1), &json!(1), &json!(3600), &json!(10800)));
    assert_eq!((all["by_day"].as_array().unwrap().len(), all["reviewers"].as_array().unwrap().len()), (1, 4));
    let found = all["reviewers"].as_array().unwrap().iter().find(|r| r["username"] == "rev").unwrap();
    assert_eq!((&found["approved"], &found["median_secs"]), (&json!(1), &json!(120)));
    assert_eq!(lee.read(&format!("{stats}?days=0&reviewer=rev")).await["totals"]["changes"], 0);
    let own = rev.read(&format!("{stats}?reviewer=lee")).await;
    assert_eq!((&own["totals"]["changes"], own["reviewers"].as_array().unwrap().len(), &own["reviewers"][0]["username"]),
               (&json!(1), 1, &json!("rev")));
    assert_eq!(lee.get(&format!("{stats}?days=5")).await.status, StatusCode::BAD_REQUEST);

    // Every change is in the audit log, without a secret, a code or a reply.
    let program = "/api/programs/games";
    lee.write(&format!("{program}/team/markers"), json!({ "username": "rev", "markers": ["final"] })).await;
    let url = lee.write(&format!("{program}/team/invite"), json!({ "role": "reviewer" })).await["url"].as_str().unwrap().to_string();
    let secret = lee.write(&format!("{program}/developers/secret"), json!({})).await["client_secret"].as_str().unwrap().to_string();
    let key = lee.write(&format!("{program}/developers/keys"), json!({ "name": "ci" })).await;
    lee.write(&format!("{program}/developers/keys/revoke"), json!({ "prefix": key["prefix"] })).await;
    lee.write(&format!("{program}/developers/addresses"), json!({ "addresses": ["https://hours.example.com/callback"] })).await;
    lee.write(&format!("{program}/replies/mine"), json!({ "replies": [{ "name": "n", "text": "zebra reply" }] })).await;
    let log = lee.get(&format!("{program}/audit?size=100")).await;
    for hidden in [url.rsplit('/').next().unwrap(), &secret, key["key"].as_str().unwrap(), "zebra"] {
        assert!(!log.body.contains(hidden), "{hidden}: {}", log.body);
    }
    let texts: Vec<String> = log.json()["rows"].as_array().unwrap().iter().map(|r| r["text"].as_str().unwrap().to_string()).collect();
    assert_eq!(texts, ["Changed the return addresses", "Revoked a program key", "Made a program key", "Made a new client secret",
                       "Made an invite", "Changed markers", "Put a submission on hold", "Made a program key"]);
    assert_eq!(log.json()["rows"][0]["by"], "lee");
    assert_eq!(log.json()["rows"][7]["by"], Value::Null, "made on the command line");
    assert_eq!(out.read("/api/programs/tools/audit").await["total"], 1, "its own key only");

    // Who may read which.
    for path in ["log", "stats", "audit"] {
        assert_eq!(out.get(&format!("{program}/{path}")).await.status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(fay.get(&format!("{program}/{path}")).await.status, StatusCode::FORBIDDEN, "{path}");
    }
    assert_eq!(rev.get(&format!("{program}/audit")).await.status, StatusCode::FORBIDDEN);
    assert_eq!(lou.get(&format!("{program}/audit")).await.status, StatusCode::OK);

    // Anybody may leave the team, a fraud member too, but not the last lead.
    let remove = format!("{program}/team/remove");
    assert_eq!(fay.send(&remove, json!({ "username": "rev" })).await.status, StatusCode::FORBIDDEN);
    fay.write(&remove, json!({ "username": "fay" })).await;
    assert_eq!(fay.get(program).await.status, StatusCode::NOT_FOUND);
    lou.write(&remove, json!({ "username": "lou" })).await;
    assert_eq!(lee.send(&remove, json!({ "username": "lee" })).await.status, StatusCode::BAD_REQUEST);
    app.finish().await;
}

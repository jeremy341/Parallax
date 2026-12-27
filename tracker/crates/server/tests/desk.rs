//! What the review desk needs on top of review.md, as docs/review-desk.md has it. All data here is made up.

mod common;

use axum::http::StatusCode;
use common::review::*;
use common::TestApp;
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

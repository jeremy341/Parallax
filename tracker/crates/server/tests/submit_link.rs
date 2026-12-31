//! A program's submit link: a form sends a person to `/submit/{slug}` and gets them back with a review page and their
//! hours. All data here is made up.

mod common;

use axum::http::StatusCode;
use common::review::*;
use common::{Resp, TestApp};
use serde_json::json;

const FORM: &str = "https://forms.example.com/f?prefill_Hours={hours}&prefill_Review={review_url}&id={submission_id}&p={project}&t={title}&r={repo_url}&d={demo_url}&w={description}&u={username}";
const DEMO: &str = "https://example.test/demo";

/// The page with everything filled in that a person types.
async fn send(p: &mut Person<'_>, slug: &str, project: &str, words: &str) -> Resp {
    let (csrf, from, to) = (p.csrf.clone(), date(ago(10.0)), date(ago(0.0)));
    let form = [("csrf", csrf.as_str()), ("project", project), ("from", &from), ("to", &to), ("demo_url", DEMO), ("description", words)];
    p.browser.post(&format!("/submit/{slug}"), &form).await
}

/// Where the page's button goes.
fn onward(body: &str) -> String {
    let button = body.split("cn-btn cn-primary\" href=\"").nth(1).unwrap_or_else(|| panic!("no button: {body}"));
    button.split('"').next().unwrap().replace("&#38;", "&")
}

async fn turn_on(lead: &mut Person<'_>, slug: &str, url: &str) -> Resp {
    lead.send(&format!("/api/programs/{slug}/developers/form"), json!({ "url": url })).await
}

async fn count(app: &TestApp, table: &str) -> i64 {
    let c = app.st.pool.get().await.unwrap();
    c.query_one(&format!("SELECT count(*) FROM {table}"), &[]).await.unwrap().get(0)
}

async fn connected(lead: &mut Person<'_>, slug: &str) -> serde_json::Value {
    lead.read(&format!("/api/programs/{slug}/queue")).await["rows"][0]["connected"].clone()
}

#[tokio::test]
async fn a_form_sends_someone_here_and_gets_them_back_with_hours_and_a_review_page() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut lea = person(&app, "Lea").await;
    let games = program(&app, "games").await;
    member(&app, &games, &lea, "lead").await;
    counted(&app, &ada, "ada/site", ago(3.0) + 10.0 * H, ago(3.0) + 12.5 * H).await;

    // Off until a lead gives it a form, and only a lead can.
    assert_eq!(ada.get("/submit/games").await.status, StatusCode::NOT_FOUND);
    assert_eq!(turn_on(&mut ada, "games", FORM).await.status, StatusCode::NOT_FOUND);
    let bad = turn_on(&mut lea, "games", "https://forms.example.com/f?x={email}").await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{}", bad.body);
    ok(&turn_on(&mut lea, "games", FORM).await);
    let settings = lea.read("/api/programs/games/developers").await;
    assert_eq!(settings["form_url"], FORM);
    assert_eq!(settings["submit_url"], format!("{}/submit/games", app.st.config.public_url));

    let nobody = app.browser().get(&format!("/submit/games?from={}", date(ago(5.0)))).await;
    assert_eq!(nobody.location(), format!("/auth/login?next=%2Fsubmit%2Fgames%3Ffrom%3D{}", date(ago(5.0))));

    let page = ada.get("/submit/games").await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    for part in ["Send your project to GAMES", "ada/site", "2h 30m", "forms.example.com", "times, commits"] {
        assert!(page.body.contains(part), "no {part}: {}", page.body);
    }

    let res = send(&mut ada, "games", "ada/site", "A <site> & more\r\n{hours}").await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert!(res.body.contains("http-equiv=\"refresh\""), "{}", res.body);
    let queue = lea.read("/api/programs/games/queue").await;
    let id = queue["rows"][0]["id"].as_i64().unwrap();
    let back = onward(&res.body);
    let review = format!("{}/review/games/s/{id}", app.st.config.public_url);
    for part in [
        "https://forms.example.com/f?prefill_Hours=2.50&".to_string(),
        format!("prefill_Review={}&", parallax_server::util::urlenc(&review)),
        format!("&id={id}&p=ada%2Fsite&t=ada%2Fsite&r=https%3A%2F%2Fgithub.com%2Fada%2Fsite&"),
        "&w=A%20%3Csite%3E%20%26%20more%0A%7Bhours%7D&u=ada".to_string(),
    ] {
        assert!(back.contains(&part), "no {part} in {back}");
    }

    // The reviewers see the evidence, and the program's server reads the same submission.
    assert_eq!(connected(&mut lea, "games").await, true);
    let work = lea.read(&base(&games, id)).await;
    assert_eq!((work["counted_now_secs"].as_i64(), work["connected"].as_bool()), (Some(9000), Some(true)));
    let read = ok(&api(&app, &games, &format!("{INTAKE}/{id}"), None).await);
    assert_eq!((read["claimed_secs"].as_i64(), read["status"].as_str()), (Some(9000), Some("waiting")));

    // Pressing twice makes one, and other words while it waits are not saved.
    let again = send(&mut ada, "games", "ada/site", "A <site> & more\r\n{hours}").await;
    assert_eq!((again.status, onward(&again.body)), (StatusCode::OK, back.clone()), "{}", again.body);
    let other = send(&mut ada, "games", "ada/site", "Other words").await;
    assert!(other.body.contains("Already waiting") && !other.body.contains("http-equiv"), "{}", other.body);
    assert_eq!(onward(&other.body), back);
    assert_eq!(count(&app, "submissions").await, 1);

    // Using the link lets the program review, and no more: its server cannot send in, or read, for this person.
    let res = api(&app, &games, INTAKE, Some(sent("ada", "sg-1", "ada/site", H))).await;
    assert_eq!((res.status, res.json()["code"].as_str()), (StatusCode::FORBIDDEN, Some("not_connected")), "{}", res.body);
    let res = api(&app, &games, INTAKE, Some(sent("ada", "link-9", "ada/site", H))).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.body);
    app.exec("UPDATE users SET is_public = FALSE").await;
    let res = api(&app, &games, "/api/v1/users/ada/trust_factor", None).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.body);

    // Changing the program's return addresses leaves the connection, removing the program in Settings ends it, and
    // sending again gives it back.
    ok(&lea.send("/api/programs/games/developers/addresses", json!({ "addresses": [] })).await);
    assert_eq!(connected(&mut lea, "games").await, true);
    let apps = ada.read("/api/app/apps").await;
    assert_eq!((apps[0]["app"].as_str(), apps[0]["host"].as_str(), &apps[0]["scopes"]), (Some("GAMES"), Some(""), &json!(["review"])));
    ada.write("/api/app/apps/disconnect", json!({ "id": apps[0]["id"] })).await;
    assert_eq!(connected(&mut lea, "games").await, false);
    let res = send(&mut ada, "games", "ada/site", "Other words").await;
    assert!(res.body.contains("Already waiting"), "{}", res.body);
    assert_eq!(connected(&mut lea, "games").await, true);
}

#[tokio::test]
async fn a_refused_send_keeps_what_was_typed_and_connects_nothing() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut lea = person(&app, "Lea").await;
    let games = program(&app, "games").await;
    member(&app, &games, &lea, "lead").await;
    ok(&turn_on(&mut lea, "games", FORM).await);
    app.exec("UPDATE programs SET verified = FALSE").await;

    let page = ada.get("/submit/games").await;
    assert!(page.body.contains("no projects for you yet") && page.body.contains("Not verified"), "{}", page.body);

    // Time older than the dates offered.
    counted(&app, &ada, "ada/old", ago(40.0), ago(40.0) + H).await;
    let res = send(&mut ada, "games", "ada/old", "Kept words").await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.body);
    assert!(res.body.contains("no counted time left") && res.body.contains("Kept words"), "{}", res.body);
    for (project, words, why) in [("ada/none", "w", "Choose a project."), ("ada/old", " ", "Add the description.")] {
        let res = send(&mut ada, "games", project, words).await;
        assert!(res.body.contains(why), "no {why}: {}", res.body);
    }
    assert_eq!((count(&app, "submissions").await, count(&app, "app_grants").await), (0, 0));

    // A form post without the session's token does nothing.
    let res = ada.browser.post("/submit/games", &[("csrf", "nope"), ("project", "ada/old")]).await;
    assert!(!res.status.is_success(), "{}", res.body);

    ok(&turn_on(&mut lea, "games", "").await);
    assert_eq!(send(&mut ada, "games", "ada/old", "w").await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn sending_again_is_a_new_round_until_approved_and_then_a_new_submission() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut lea = person(&app, "Lea").await;
    let games = program(&app, "games").await;
    member(&app, &games, &lea, "lead").await;
    ok(&turn_on(&mut lea, "games", FORM).await);
    counted(&app, &ada, "ada/site", ago(5.0), ago(5.0) + H).await;
    // Connected as an app already, without review.
    connect(&app, &games, &ada, "{profile}").await;
    let page = ada.get("/submit/games").await;
    assert!(page.body.contains("lets it send your work in"), "{}", page.body);

    assert_eq!(send(&mut ada, "games", "ada/site", "One").await.status, StatusCode::OK);
    let apps = ada.read("/api/app/apps").await;
    assert_eq!((&apps[0]["host"], &apps[0]["scopes"]), (&json!("hours.example.com"), &json!(["profile", "review"])));
    assert_eq!(count(&app, "app_grants").await, 1);

    let first = lea.read("/api/programs/games/queue").await["rows"][0]["id"].as_i64().unwrap();
    let changes = json!({ "outcome": "changes", "reasons": ["readme_missing"], "message": "Add a README." });
    ok(&decide(&mut lea, &games, first, changes).await);
    assert_eq!(send(&mut ada, "games", "ada/site", "Two").await.status, StatusCode::OK);
    let read = ok(&api(&app, &games, &format!("{INTAKE}/{first}"), None).await);
    assert_eq!((read["round"].as_i64(), read["status"].as_str()), (Some(2), Some("waiting")));

    ok(&decide(&mut lea, &games, first, approve()).await);
    counted(&app, &ada, "ada/site", ago(2.0), ago(2.0) + 2.0 * H).await;
    let res = send(&mut ada, "games", "ada/site", "Three").await;
    assert!(onward(&res.body).contains("prefill_Hours=2.00&"), "{}", res.body);
    assert_eq!(count(&app, "submissions").await, 2);
}

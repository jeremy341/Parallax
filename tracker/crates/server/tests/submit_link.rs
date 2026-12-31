//! A program's submit link: a form sends a person to `/submit/{slug}`, they allow the program to read some projects and
//! dates, and they land back on the form with their id, hours and a claim. All data here is made up.

mod common;

use axum::http::StatusCode;
use common::review::*;
use common::{Resp, TestApp};
use serde_json::json;

const FORM: &str = "https://forms.example.com/f?prefill_Hours={hours}&prefill_Claim={claim_id}&u={user_id}&n={username}&p={project}&from={from}&to={to}";

/// The page with projects ticked and the last ten days.
async fn send(p: &mut Person<'_>, slug: &str, projects: &[&str]) -> Resp {
    let (csrf, from, to) = (p.csrf.clone(), date(ago(10.0)), date(ago(0.0)));
    let names: Vec<String> = (0..projects.len()).map(|i| format!("pick{i}")).collect();
    let mut form = vec![("csrf", csrf.as_str()), ("from", from.as_str()), ("to", to.as_str())];
    form.extend(names.iter().map(String::as_str).zip(projects.iter().copied()));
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

fn claim_of(url: &str) -> i64 {
    url.split("prefill_Claim=").nth(1).unwrap().split('&').next().unwrap().parse().unwrap()
}

#[tokio::test]
async fn a_form_sends_someone_here_and_gets_them_back_with_hours_and_a_claim() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut lea = person(&app, "Lea").await;
    let games = program(&app, "games").await;
    member(&app, &games, &lea, "lead").await;
    counted(&app, &ada, "ada/site", ago(3.0) + 10.0 * H, ago(3.0) + 12.5 * H).await;
    counted(&app, &ada, "ada/diary", ago(3.0) + 14.0 * H, ago(3.0) + 15.0 * H).await;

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
    for part in ["Send your project to GAMES", "ada/site", "2h 30m", "forms.example.com", "your timeline", "keep copies"] {
        assert!(page.body.contains(part), "no {part}: {}", page.body);
    }

    let res = send(&mut ada, "games", &["ada/site"]).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert!(res.body.contains("http-equiv=\"refresh\""), "{}", res.body);
    let back = onward(&res.body);
    let claim = claim_of(&back);
    assert_eq!(
        back,
        format!(
            "https://forms.example.com/f?prefill_Hours=2.50&prefill_Claim={claim}&u={}&n=ada&p=ada%2Fsite&from={}&to={}",
            ada.id,
            date(ago(10.0)),
            date(ago(0.0))
        )
    );

    // The program reads the claim and that project, and not the other one.
    let read = ok(&api(&app, &games, &format!("/api/v1/program/claims/{claim}"), None).await);
    assert_eq!((read["counted_secs"].as_i64(), read["still_matches"].as_bool()), (Some(9000), Some(true)), "{read}");
    let other = format!("/api/v1/program/people/{}/time?start={}&end={}&projects=ada/diary", ada.id, date(ago(10.0)), date(ago(0.0)));
    assert_eq!(api(&app, &games, &other, None).await.status, StatusCode::FORBIDDEN);
    let apps = ada.read("/api/app/apps").await;
    assert_eq!((apps[0]["app"].as_str(), &apps[0]["scopes"]), (Some("GAMES"), &json!(["review"])));
    assert_eq!(apps[0]["allowed"][0]["projects"], json!(["ada/site"]));
    // Using the link does not open the rest of what a connection can.
    app.exec("UPDATE users SET is_public = FALSE").await;
    assert_eq!(api(&app, &games, "/api/v1/users/ada/trust_factor", None).await.status, StatusCode::NOT_FOUND);

    // Pressing twice makes one claim; more work makes another, and the first keeps what it said.
    let again = send(&mut ada, "games", &["ada/site"]).await;
    assert_eq!(claim_of(&onward(&again.body)), claim, "{}", again.body);
    counted(&app, &ada, "ada/site", ago(2.0), ago(2.0) + H).await;
    let more = send(&mut ada, "games", &["ada/site"]).await;
    assert!(onward(&more.body).contains("prefill_Hours=3.50&"), "{}", more.body);
    assert_ne!(claim_of(&onward(&more.body)), claim);
    assert_eq!(count(&app, "claims").await, 2);
    assert_eq!(count(&app, "app_grants").await, 1);
    assert_eq!(count(&app, "grant_windows").await, 1);

    // A program cannot take the refs the link uses.
    let body = json!({ "user": "ada", "projects": ["ada/site"], "start": date(ago(10.0)), "end": date(ago(0.0)),
                       "external_ref": "link-9" });
    assert_eq!(api(&app, &games, "/api/v1/program/claims", Some(body)).await.status, StatusCode::BAD_REQUEST);

    // Connecting the program as an app afterwards keeps what the link allowed.
    allow(&app, &mut ada, &games, "profile", &[], &date(ago(10.0)), &date(ago(0.0))).await;
    ok(&api(&app, &games, &format!("/api/v1/program/claims/{claim}"), None).await);

    // Changing return addresses aside, removing it in Settings stops the reading.
    let apps = ada.read("/api/app/apps").await;
    ada.write("/api/app/apps/disconnect", json!({ "id": apps[0]["id"] })).await;
    assert_eq!(api(&app, &games, &format!("/api/v1/program/claims/{claim}"), None).await.status, StatusCode::NOT_FOUND);
    app.finish().await;
}

#[tokio::test]
async fn a_refused_send_keeps_what_was_ticked_and_allows_nothing() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut lea = person(&app, "Lea").await;
    let games = program(&app, "games").await;
    member(&app, &games, &lea, "lead").await;
    ok(&turn_on(&mut lea, "games", FORM).await);
    app.exec("UPDATE programs SET verified = FALSE").await;

    let page = ada.get("/submit/games").await;
    assert!(page.body.contains("no projects for you yet") && page.body.contains("Not verified"), "{}", page.body);

    // Time older than the dates asked for.
    counted(&app, &ada, "ada/old", ago(40.0), ago(40.0) + H).await;
    let res = send(&mut ada, "games", &["ada/old"]).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.body);
    assert!(res.body.contains("no counted time to send") && res.body.contains("value=\"ada/old\" checked"), "{}", res.body);
    for (projects, why) in [(&[][..], "Tick the projects"), (&["ada/none"][..], "not on your list")] {
        let res = send(&mut ada, "games", projects).await;
        assert!(res.body.contains(why), "no {why}: {}", res.body);
    }
    for table in ["claims", "app_grants", "grant_windows"] {
        assert_eq!(count(&app, table).await, 0, "{table}");
    }

    // A form post without the session's token does nothing.
    let res = ada.browser.post("/submit/games", &[("csrf", "nope"), ("pick0", "ada/old")]).await;
    assert!(!res.status.is_success(), "{}", res.body);

    ok(&turn_on(&mut lea, "games", "").await);
    assert_eq!(send(&mut ada, "games", &["ada/old"]).await.status, StatusCode::NOT_FOUND);
    app.finish().await;
}

#[tokio::test]
async fn open_picture_requests_are_named_before_going_on() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut lea = person(&app, "Lea").await;
    let games = program(&app, "games").await;
    member(&app, &games, &lea, "lead").await;
    ok(&turn_on(&mut lea, "games", FORM).await);
    let start = ago(3.0) + 10.0 * H;
    counted(&app, &ada, "ada/site", start, start + H).await;
    app.exec(&format!(
        "INSERT INTO proof_requests (user_id, device_id, reason, day, start_ts, end_ts, due_ts)
         SELECT user_id, id, 'random', '2026-01-01', {start}, {}, {} FROM devices WHERE user_id = {}",
        start + 600.0,
        start + 30.0 * 86_400.0,
        ada.id
    ))
    .await;
    let res = send(&mut ada, "games", &["ada/site"]).await;
    assert!(res.body.contains("open requests: 1") && !res.body.contains("http-equiv"), "{}", res.body);
    onward(&res.body);
    app.finish().await;
}

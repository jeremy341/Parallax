mod common;

use axum::http::{header, Method, StatusCode};
use common::review::{person, Person};
use common::{upload, Chain, Resp, TestApp};
use parallax_server::util::now;
use serde_json::{json, Value};

async fn send(app: &TestApp, token: &str, chain: &mut Chain) {
    let r = upload(app, token, chain.take()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
}

async fn work(app: &TestApp, p: &Person<'_>) {
    let mut chain = Chain::default();
    chain.editing("ada/game", now() - 3.0 * 3600.0, now() - 3600.0);
    chain.editing("ada/private", now() - 3500.0, now() - 3000.0);
    send(app, &p.token, &mut chain).await;
}

fn path(badge: &Value) -> String {
    let url = badge["url"].as_str().unwrap();
    url[url.find("/badge/").unwrap()..].to_string()
}

async fn fetch(app: &TestApp, path: &str) -> Resp {
    app.api(Method::GET, path, None, None).await
}

#[tokio::test]
async fn a_badge_is_off_until_made_and_its_address_ends_when_turned_off() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut eve = person(&app, "Eve").await;
    work(&app, &ada).await;
    assert_eq!(ada.read("/api/app/badges").await["badges"], json!([]));

    let badge = ada.write("/api/app/badges", json!({ "project": "ada/game", "label": "<b>&\"game\"" })).await;
    let at = path(&badge);
    assert!(at.len() > 40, "{at}");
    let res = fetch(&app, &at).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.headers[header::CONTENT_TYPE], "image/svg+xml; charset=utf-8");
    assert_eq!(res.headers[header::CACHE_CONTROL], "public, max-age=300");
    assert!(res.body.contains("&lt;b&gt;&amp;&quot;game&quot;") && !res.body.contains("<b>"), "{}", res.body);
    // The counted hours of the project's page, and neither the project's name nor the other project's time.
    let total = ada.read("/api/app/project?name=ada%2Fgame").await["total_counted_s"].as_f64().unwrap();
    assert!(res.body.contains(&format!(">{:.1} h<", total / 3600.0)), "{total}: {}", res.body);
    assert!(!res.body.contains("ada/"));

    // The same project again keeps the address.
    assert_eq!(path(&ada.write("/api/app/badges", json!({ "project": "ada/game" })).await), at);

    // Someone else can neither see it nor turn it off, nor make one for a project that is not theirs.
    assert_eq!(eve.read("/api/app/badges").await["badges"], json!([]));
    assert_eq!(eve.send("/api/app/badges/delete", json!({ "project": "ada/game" })).await.status, StatusCode::NOT_FOUND);
    let not_theirs = eve.send("/api/app/badges", json!({ "project": "ada/game" })).await;
    let unknown = eve.send("/api/app/badges", json!({ "project": "no/such" })).await;
    assert_eq!((not_theirs.status, &not_theirs.body), (unknown.status, &unknown.body));
    assert_eq!(app.api(Method::GET, "/api/app/badges", None, None).await.status, StatusCode::UNAUTHORIZED);

    assert_eq!(ada.send("/api/app/badges/delete", json!({ "project": "ada/game" })).await.status, StatusCode::OK);
    let off = fetch(&app, &at).await;
    let never = fetch(&app, "/badge/b0000000000000000000000000000000000000000000.svg").await;
    assert_eq!((off.status, &off.body), (never.status, &never.body));
    assert_eq!(off.status, StatusCode::NOT_FOUND);
    let again = path(&ada.write("/api/app/badges", json!({ "project": "ada/game" })).await);
    assert_ne!(again, at, "a new address");
    assert_eq!(fetch(&app, &at).await.status, StatusCode::NOT_FOUND);
    app.finish().await;
}

#[tokio::test]
async fn a_hidden_project_or_a_banned_account_shows_no_badge() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    work(&app, &ada).await;
    let at = path(&ada.write("/api/app/badges", json!({ "project": "ada/game" })).await);
    app.exec(&format!("UPDATE projects SET hidden = TRUE WHERE user_id = {} AND id = 'ada/game'", ada.id)).await;
    assert_eq!(fetch(&app, &at).await.status, StatusCode::NOT_FOUND);
    assert_eq!(ada.send("/api/app/badges", json!({ "project": "ada/game" })).await.status, StatusCode::CONFLICT);
    app.exec(&format!("UPDATE projects SET hidden = FALSE WHERE user_id = {}", ada.id)).await;
    assert_eq!(fetch(&app, &at).await.status, StatusCode::OK);
    app.exec(&format!("UPDATE users SET trust = 'banned' WHERE id = {}", ada.id)).await;
    assert_eq!(fetch(&app, &at).await.status, StatusCode::NOT_FOUND);
    app.finish().await;
}

#[tokio::test]
async fn a_replay_is_the_owners_day_in_order() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut eve = person(&app, "Eve").await;
    // Ten minutes each side of midnight in UTC, two days ago.
    let midnight = ((now() / 86_400.0).floor() - 2.0) * 86_400.0;
    let mut chain = Chain::default();
    chain.editing("ada/game", midnight - 600.0, midnight + 600.0);
    send(&app, &ada.token, &mut chain).await;
    let day = |t: f64| chrono::DateTime::from_timestamp(t as i64, 0).unwrap().format("%Y-%m-%d").to_string();

    let got = ada.read(&format!("/api/app/replay?date={}", day(midnight))).await;
    let spans = got["spans"].as_array().unwrap();
    assert!(!spans.is_empty() && got["day_end_ts"].as_f64().unwrap() - got["day_start_ts"].as_f64().unwrap() == 86_400.0, "{got}");
    assert_eq!((spans[0]["project"].as_str(), spans[0]["start_s"].as_f64()), (Some("ada/game"), Some(0.0)));
    let secs: f64 = spans.iter().map(|s| s["end_s"].as_f64().unwrap() - s["start_s"].as_f64().unwrap()).sum();
    assert!((secs - 600.0).abs() < 90.0, "{secs}");
    assert_eq!((got["computers"].as_array().unwrap().len(), spans[0]["computer"].as_u64()), (1, Some(0)));
    assert!((got["stored_s"].as_f64().unwrap() - secs).abs() < 1.0, "{got}");
    // Languages are cut to the counted time; tools are the day's prompt counts.
    app.exec(&format!(
        "INSERT INTO heartbeats (user_id, time, entity_hash, language) VALUES ({0}, {1}, 'a', 'Rust'), ({0}, {2}, 'b', 'Go')",
        ada.id, midnight - 60.0, midnight + 3600.0
    ))
    .await;
    app.exec(&format!(
        "INSERT INTO user_tool_days (user_id, day, project, harness, prompts) VALUES ({}, '{}', 'ada/game', 'claude-code', 4)",
        ada.id,
        day(midnight)
    ))
    .await;
    let with = ada.read(&format!("/api/app/replay?date={}", day(midnight))).await;
    let told: Vec<&str> = with["languages"].as_array().unwrap().iter().map(|l| l["language"].as_str().unwrap()).collect();
    assert!(!told.is_empty() && told.iter().all(|l| *l == "Rust"), "{with}");
    let rust: f64 = with["languages"].as_array().unwrap().iter().map(|l| l["end_s"].as_f64().unwrap() - l["start_s"].as_f64().unwrap()).sum();
    assert!((rust - 60.0).abs() < 1.0, "{rust}");
    assert_eq!((with["tools"][0]["project"].as_str(), with["tools"][0]["prompts"].as_i64()), (Some("ada/game"), Some(4)));
    let other = eve.read(&format!("/api/app/replay?date={}", day(midnight))).await;
    assert_eq!((&other["languages"], &other["tools"], &other["computers"]), (&json!([]), &json!([]), &json!([])));

    let before = ada.read(&format!("/api/app/replay?date={}", day(midnight - 1.0))).await;
    assert!(before["spans"].as_array().unwrap().iter().all(|s| s["end_s"].as_f64().unwrap() <= 86_400.0));

    assert_eq!(eve.read(&format!("/api/app/replay?date={}", day(midnight))).await["spans"], json!([]));
    assert_eq!(app.api(Method::GET, "/api/app/replay", None, None).await.status, StatusCode::UNAUTHORIZED);
    for bad in ["tomorrow", "9999-01-01", "1969-12-31"] {
        assert_eq!(ada.get(&format!("/api/app/replay?date={bad}")).await.status, StatusCode::BAD_REQUEST, "{bad}");
    }
    app.finish().await;
}

#[tokio::test]
async fn hackatimes_badge_paths_draw_public_time_and_nothing_hidden() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    work(&app, &ada).await;
    app.exec(&format!("UPDATE projects SET repo_url = 'https://github.com/Org/Repo' WHERE user_id = {} AND id = 'ada/game'", ada.id)).await;
    app.exec(&format!("UPDATE projects SET hidden = TRUE WHERE user_id = {} AND id = 'ada/private'", ada.id)).await;
    let badge = |rest: &str| format!("/api/v1/badge/ada/{rest}");

    let res = fetch(&app, &badge("project/ada/game")).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.headers[header::CONTENT_TYPE], "image/svg+xml; charset=utf-8");
    assert_eq!(res.headers[header::ACCESS_CONTROL_ALLOW_ORIGIN], "*");
    assert!(res.body.contains(">coding time<") && res.body.contains(">2h 0m<") && res.body.contains("#007ec6"), "{}", res.body);
    // The legacy path, the repository, an account number, a list (hidden and unknown names skipped) and aliases.
    for path in [
        badge("ada/game"),
        badge("ada%2Fgame"),
        badge("repo/Org/Repo"),
        badge("Org/Repo"),
        format!("/api/v1/badge/{}/project/ada/game", ada.id),
        badge("project/ada%2Fgame,ada%2Fprivate,nope"),
        badge("project/ada/game?aliases=ada/private,ada/game"),
    ] {
        let same = fetch(&app, &path).await;
        assert_eq!((same.status, &same.body), (StatusCode::OK, &res.body), "{path}");
    }

    let hidden = fetch(&app, &badge("project/ada/private")).await;
    let unknown = fetch(&app, &badge("project/ada/nothing")).await;
    assert_eq!((hidden.status, &hidden.body), (unknown.status, &unknown.body));
    assert_eq!((unknown.status, unknown.json()), (StatusCode::NOT_FOUND, json!({ "error": "Project not found" })));
    assert_eq!(fetch(&app, &badge("ada/private")).await.body, unknown.body);

    let styled = fetch(&app, &badge("ada/game?label=%3C%2Ftext%3E%22&color=fff&labelColor=%22%3E%3Cscript")).await;
    assert!(styled.body.contains("&lt;/text&gt;&quot;") && !styled.body.contains("<script"), "{}", styled.body);
    assert!(styled.body.contains("fill=\"#fff\"") && styled.body.contains("fill=\"#555\""), "{}", styled.body);
    assert!(fetch(&app, &badge("ada/game?color=url(x)")).await.body.contains("#007ec6"));

    let nobody = fetch(&app, "/api/v1/badge/nobody/ada/game").await;
    assert_eq!((nobody.status, nobody.json()), (StatusCode::NOT_FOUND, json!({ "error": "User not found" })));
    app.exec(&format!("DELETE FROM user_days WHERE user_id = {}", ada.id)).await;
    let empty = fetch(&app, &badge("ada/game")).await;
    assert_eq!((empty.status, empty.body.as_str()), (StatusCode::BAD_REQUEST, ""));
    app.exec("UPDATE users SET is_public = FALSE").await;
    let private = fetch(&app, &badge("ada/game")).await;
    assert_eq!((private.status, private.json()), (StatusCode::FORBIDDEN, json!({ "error": "User has disabled public stats" })));
    app.finish().await;
}

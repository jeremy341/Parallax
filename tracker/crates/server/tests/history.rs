//! Deleting days and projects from one's own history. All data here is made up.

mod common;

use axum::http::{Method, StatusCode};
use common::review::{ago, counted, date, person, Person, H};
use common::{Chain, TestApp};
use parallax_core::event::Kind;
use parallax_server::util::now;
use parallax_server::{accounts, credit};
use serde_json::{json, Value};

async fn upload(app: &TestApp, token: &str, chain: &Chain) {
    let res = app.api(Method::POST, "/api/v1/events", Some(json!({ "events": chain.events })), Some(token)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
}

/// Counted seconds of a project in the stored daily totals.
async fn total(app: &TestApp, p: &Person<'_>, project: &str) -> f64 {
    let c = app.st.pool.get().await.unwrap();
    c.query_one(
        "SELECT COALESCE(sum(seconds), 0)::float8 FROM user_days WHERE user_id = $1 AND project = $2 AND class <> 'agent'",
        &[&p.id, &project],
    )
    .await
    .unwrap()
    .get(0)
}

async fn rows(app: &TestApp, table: &str, p: &Person<'_>) -> i64 {
    let sql = match table {
        "events" => "SELECT count(*) FROM events e JOIN devices d ON d.id = e.device_id WHERE d.user_id = $1".to_string(),
        table => format!("SELECT count(*) FROM {table} WHERE user_id = $1"),
    };
    app.count(&sql, p.id).await
}

/// An hour of work on `first` two days ago and half an hour on `second` yesterday.
fn two_days(first: &str, second: &str) -> Chain {
    let mut chain = Chain::default();
    let a = ago(2.0) + 10.0 * H;
    chain.editing(first, a, a + H);
    chain.push(a + H + 1.0, Some(first), Kind::Pause { until: a + H + 2.0 });
    let b = ago(1.0) + 10.0 * H;
    chain.editing(second, b, b + H / 2.0);
    chain
}

async fn heartbeat(app: &TestApp, key: &str, project: &str, ts: f64) {
    let body = json!({ "entity": "/x/main.rs", "type": "file", "time": ts, "project": project, "language": "Rust" });
    let res = app.api(Method::POST, "/api/v1/users/current/heartbeats", Some(body), Some(key)).await;
    assert_eq!(res.status, StatusCode::ACCEPTED, "{}", res.body);
}

async fn tokens(app: &TestApp, token: &str, project: &str, ts: f64) {
    let hour = (ts as i64) / 3600 * 3600;
    let row = json!({ "hour": hour, "harness": "claude-code", "model": "m", "project": project, "input": 10, "output": 5, "cache_read": 0, "cache_write": 0 });
    let res = app.api(Method::POST, "/api/v1/tokens", Some(json!({ "hours": [row] })), Some(token)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
}

#[tokio::test]
async fn deleted_days_take_everything_with_them_and_do_not_come_back() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    app.exec(&format!("UPDATE users SET tokens_on = TRUE WHERE id = {}", ada.id)).await;
    let key = accounts::new_editor_key(&app.st, ada.id).await.ok().unwrap();
    let day = ago(2.0) + 10.0 * H;
    let chain = two_days("ada/old", "ada/game");
    upload(&app, &ada.token, &chain).await;
    heartbeat(&app, &key, "ada/old", day + 30.0).await;
    heartbeat(&app, &key, "ada/game", ago(1.0) + 10.0 * H + 30.0).await;
    tokens(&app, &ada.token, "ada/old", day).await;
    app.exec(&format!(
        "INSERT INTO hackatime_days (user_id, day, project, seconds, source) VALUES ({}, '{}', 'x', 60, 'api')",
        ada.id,
        date(day)
    ))
    .await;
    let kept = total(&app, &ada, "ada/game").await;
    let went = total(&app, &ada, "ada/old").await;
    assert!(kept > 1000.0 && went > 3000.0, "{kept} {went}");
    let events = rows(&app, "events", &ada).await;

    let path = format!("/api/app/history/preview?from={d}&to={d}", d = date(day));
    let preview = ada.read(&path).await;
    assert_eq!(preview["days"], 1);
    assert_eq!(preview["counted_s"].as_f64().unwrap(), went);
    assert_eq!(preview["heartbeats"], 1);
    assert_eq!(preview["confirm"], "delete");
    assert!(preview["events"].as_i64().unwrap() > 60);
    assert_eq!(rows(&app, "events", &ada).await, events, "a preview changes nothing");

    let ask = json!({ "from": date(day), "to": date(day), "confirm": "yes" });
    assert_eq!(ada.send("/api/app/history/delete", ask).await.status, StatusCode::BAD_REQUEST);
    let ask = json!({ "from": date(day), "to": date(day), "confirm": "delete", "csrf": "nope" });
    assert_eq!(ada.send("/api/app/history/delete", ask).await.status, StatusCode::FORBIDDEN);
    let ask = json!({ "from": date(day), "to": date(day), "confirm": "delete" });
    let done = ada.write("/api/app/history/delete", ask).await;
    assert_eq!(done["ok"], true);

    let gone = |app: &TestApp| {
        let c = format!("SELECT (SELECT count(*) FROM spans WHERE user_id = $1 AND start_ts < {end}) + (SELECT count(*) FROM heartbeats WHERE user_id = $1 AND time < {end})
             + (SELECT count(*) FROM token_hours WHERE user_id = $1) + (SELECT count(*) FROM hackatime_days WHERE user_id = $1)
             + (SELECT count(*) FROM events e JOIN devices d ON d.id = e.device_id WHERE d.user_id = $1 AND e.ts < {end})
             + (SELECT count(*) FROM projects WHERE user_id = $1 AND id = 'ada/old')", end = ago(1.0));
        let (st, id) = (app.st.clone(), ada.id);
        async move {
            let conn = st.pool.get().await.unwrap();
            conn.query_one(&c, &[&id]).await.unwrap().get::<_, i64>(0)
        }
    };
    assert_eq!(gone(&app).await, 0);
    assert_eq!(total(&app, &ada, "ada/old").await, 0.0);
    assert_eq!(total(&app, &ada, "ada/game").await, kept);

    // A second computer with the same log, and every other way in.
    let desk = ada.browser.pair("desk").await;
    upload(&app, &desk, &chain).await;
    heartbeat(&app, &key, "ada/old", day + 30.0).await;
    tokens(&app, &ada.token, "ada/old", day).await;
    assert_eq!(gone(&app).await, 0, "nothing came back");
    assert_eq!(total(&app, &ada, "ada/old").await, 0.0);
    assert_eq!(total(&app, &ada, "ada/game").await, kept);
    credit::rebuild_user(&app.st.pool, ada.id).await.unwrap();
    assert_eq!(total(&app, &ada, "ada/old").await, 0.0);
    assert!(total(&app, &ada, "ada/game").await <= kept);

    let log: String = app.st.pool.get().await.unwrap()
        .query_one("SELECT detail::text FROM audit_log WHERE action = 'history.delete'", &[]).await.unwrap().get(0);
    assert!(!log.contains("ada/") && !log.contains(&date(day)), "{log}");
    let export = ada.get("/settings/export").await.body;
    assert!(export.contains("\"deleted_history\":[{") && !export.contains("ada/old"), "the export keeps no content");
    app.finish().await;
}

#[tokio::test]
async fn a_deleted_project_goes_and_no_other_gains() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let desk = ada.browser.pair("desk").await;
    let t = ago(1.0) + 10.0 * H;
    // Two computers at once for half an hour.
    let mut laptop = Chain::default();
    laptop.editing("ada/secret", t, t + H);
    let mut other = Chain::default();
    other.editing("ada/game", t + H / 2.0, t + 1.5 * H);
    upload(&app, &ada.token, &laptop).await;
    upload(&app, &desk, &other).await;
    let (secret, game) = (total(&app, &ada, "ada/secret").await, total(&app, &ada, "ada/game").await);
    assert!(secret > 0.0 && game > 0.0);
    app.exec(&format!("INSERT INTO goals (user_id, period, project, target_secs) VALUES ({}, 'day', 'ada/secret', 60)", ada.id)).await;

    let preview = ada.read("/api/app/history/preview?project=ada/secret").await;
    assert_eq!(preview["counted_s"].as_f64().unwrap(), secret);
    assert_eq!(preview["confirm"], "ada/secret");
    let ask = json!({ "project": "ada/secret", "confirm": "delete" });
    assert_eq!(ada.send("/api/app/history/delete", ask).await.status, StatusCode::BAD_REQUEST);
    ada.write("/api/app/history/delete", json!({ "project": "ada/secret", "confirm": "ada/secret" })).await;

    let check = |secret: f64, now_game: f64| {
        assert_eq!(secret, 0.0);
        assert!(now_game <= game + 0.01 && now_game > game - 5.0, "{now_game} was {game}");
    };
    check(total(&app, &ada, "ada/secret").await, total(&app, &ada, "ada/game").await);
    assert_eq!(rows(&app, "goals", &ada).await, 0);
    // Worked out again from what is left: the seconds the deleted project had stay empty.
    credit::rebuild_user(&app.st.pool, ada.id).await.unwrap();
    check(total(&app, &ada, "ada/secret").await, total(&app, &ada, "ada/game").await);

    // The old log again, from a new computer.
    let third = ada.browser.pair("third").await;
    upload(&app, &third, &laptop).await;
    check(total(&app, &ada, "ada/secret").await, total(&app, &ada, "ada/game").await);
    assert_eq!(app.count("SELECT count(*) FROM events e JOIN devices d ON d.id = e.device_id WHERE d.user_id = $1 AND e.project = 'ada/secret'", ada.id).await, 0);
    assert_eq!(app.count("SELECT count(*) FROM projects WHERE user_id = $1 AND id = 'ada/secret'", ada.id).await, 0);

    // Work done on it afterwards is new work.
    let fourth = ada.browser.pair("fourth").await;
    let mut later = Chain::default();
    later.editing("ada/secret", now() + 1.0, now() + 181.0);
    upload(&app, &fourth, &later).await;
    assert!(total(&app, &ada, "ada/secret").await > 60.0);
    app.finish().await;
}

#[tokio::test]
async fn merged_projects_wrong_asks_and_two_at_once() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut bob = person(&app, "Bob").await;
    let t = ago(3.0) + 10.0 * H;
    counted(&app, &ada, "ada/old", t, t + H).await;
    counted(&app, &ada, "ada/game", t + 2.0 * H, t + 3.0 * H).await;
    counted(&app, &bob, "ada/game", t, t + H).await;
    let csrf = ada.csrf.clone();
    let res = ada.browser.post("/settings/projects/merge", &[("from", "ada/old"), ("into", "ada/game"), ("csrf", &csrf)]).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    let merged = ada.get("/api/app/history/preview?project=ada/old").await;
    assert_eq!(merged.status, StatusCode::BAD_REQUEST, "{}", merged.body);
    for bad in ["", "?project=nope", "?from=2026-01-02&to=2026-01-01", "?from=2999-01-01&to=2999-01-02", "?from=2026-01-01",
        "?from=2026-01-01&to=2026-01-02&project=ada/game"]
    {
        let res = ada.get(&format!("/api/app/history/preview{bad}")).await;
        assert!(res.status == StatusCode::BAD_REQUEST || res.status == StatusCode::NOT_FOUND, "{bad}: {}", res.body);
    }
    assert_eq!(app.api(Method::GET, "/api/app/history/preview?project=ada/game", None, None).await.status, StatusCode::UNAUTHORIZED);

    let ask = json!({ "project": "ada/game", "confirm": "ada/game", "csrf": ada.csrf });
    let cookies = ada.browser.jar.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
    let send = || {
        let req = axum::http::Request::post("/api/app/history/delete")
            .header("cookie", &cookies)
            .header("origin", &app.url)
            .header("content-type", "application/json")
            .body(axum::body::Body::from(ask.to_string()))
            .unwrap();
        app.send(req)
    };
    let (a, b) = tokio::join!(send(), send());
    let mut statuses = [a.status, b.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::NOT_FOUND], "{} {}", a.body, b.body);
    for table in ["spans", "projects", "project_links", "project_aliases", "user_days"] {
        assert_eq!(rows(&app, table, &ada).await, 0, "{table}");
    }
    assert_eq!(rows(&app, "spans", &bob).await, 1, "another person's is untouched");
    let preview: Value = bob.read("/api/app/history/preview?project=ada/game").await;
    assert_eq!(preview["project"], "ada/game");
    accounts::delete(&app.st.pool, ada.id).await.unwrap();
    assert_eq!(rows(&app, "deleted_history", &ada).await, 0);
    app.finish().await;
}

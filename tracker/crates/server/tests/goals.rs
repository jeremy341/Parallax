mod common;

use axum::http::{Method, StatusCode};
use chrono::{Datelike, Days, TimeZone, Timelike, Utc};
use common::review::{person, Person};
use common::{upload, Chain, Resp, TestApp};
use parallax_server::api::goals::progress;
use parallax_server::util::now;
use serde_json::{json, Value};

async fn set(p: &mut Person<'_>, period: &str, project: Option<&str>, minutes: i64) -> Resp {
    p.send("/api/app/goals", json!({ "period": period, "project": project, "target_minutes": minutes })).await
}

async fn send(app: &TestApp, token: &str, chain: &mut Chain) {
    let r = upload(app, token, chain.take()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
}

/// A zone where it is around noon now, so "today" in a test never crosses midnight.
fn midday_zone() -> String {
    let offset = 12 - i64::from(Utc::now().hour());
    format!("Etc/GMT{:+}", -offset)
}

fn goal(list: &Value, period: &str, project: Value) -> Value {
    list["goals"].as_array().unwrap().iter().find(|g| g["period"] == period && g["project"] == project).cloned().unwrap()
}

fn close(a: &Value, b: f64) {
    assert!((a.as_f64().unwrap() - b).abs() < 1.0, "{a} and {b}");
}

#[tokio::test]
async fn progress_is_the_dashboards_counted_time() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    app.exec(&format!("UPDATE users SET timezone = '{}' WHERE id = {}", midday_zone(), ada.id)).await;
    let mut chain = Chain::default();
    chain.editing("ada/game", now() - 3.0 * 3600.0, now() - 2.0 * 3600.0);
    chain.editing("ada/tool", now() - 3600.0, now() - 1800.0);
    send(&app, &ada.token, &mut chain).await;

    for (period, project, minutes) in [("day", None, 120), ("week", None, 600), ("day", Some("ada/game"), 30)] {
        assert_eq!(set(&mut ada, period, project, minutes).await.status, StatusCode::OK);
    }
    let dash = ada.read("/api/app/dashboard").await;
    let goals = ada.read("/api/app/goals").await;
    let today = dash["today"]["counted_s"].as_f64().unwrap();
    assert!(today > 5000.0, "{today}");
    close(&goal(&goals, "day", Value::Null)["done_s"], today);
    let game = dash["today_detail"]["projects"].as_array().unwrap().iter().find(|p| p["name"] == "ada/game").unwrap();
    close(&goal(&goals, "day", json!("ada/game"))["done_s"], game["seconds"].as_f64().unwrap());
    assert!(goal(&goals, "week", Value::Null)["done_s"].as_f64().unwrap() >= today - 1.0);
    assert_eq!(goals["projects"], json!(["ada/tool", "ada/game"]));

    // Setting it again replaces the target.
    set(&mut ada, "day", None, 90).await;
    let goals = ada.read("/api/app/goals").await;
    assert_eq!((goals["goals"].as_array().unwrap().len(), goal(&goals, "day", Value::Null)["target_s"].as_i64()), (3, Some(5400)));
    app.finish().await;
}

#[tokio::test]
async fn days_and_weeks_turn_over_at_local_midnight_on_mondays() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let tz = chrono_tz::Pacific::Auckland;
    app.exec(&format!("UPDATE users SET timezone = 'Pacific/Auckland' WHERE id = {}", ada.id)).await;
    // The last Monday midnight that is over an hour past.
    let mut day = Utc::now().with_timezone(&tz).date_naive();
    let midnight = loop {
        let start = tz.from_local_datetime(&day.and_hms_opt(0, 0, 0).unwrap()).earliest().unwrap().timestamp() as f64;
        if day.weekday() == chrono::Weekday::Mon && start < now() - 3600.0 {
            break start;
        }
        day = day.checked_sub_days(Days::new(1)).unwrap();
    };
    let mut chain = Chain::default();
    chain.editing("ada/game", midnight - 1800.0, midnight + 1200.0);
    send(&app, &ada.token, &mut chain).await;
    set(&mut ada, "day", None, 60).await;
    set(&mut ada, "week", None, 60).await;

    let at = |t: f64| progress(&app.st, ada.id, tz, t);
    let done = |goals: &[parallax_server::api::goals::Goal], period: &str| goals.iter().find(|g| g.period == period).unwrap().done_s;
    let (before, counted) = at(midnight - 1.0).await.unwrap();
    assert_eq!(counted.today, day.pred_opt().unwrap());
    let (after, counted) = at(midnight + 2000.0).await.unwrap();
    assert_eq!((counted.today, counted.monday), (day, day));
    for period in ["day", "week"] {
        assert!((done(&after, period) - 1200.0).abs() < 90.0, "{period} after: {}", done(&after, period));
    }
    // Sunday's figures end at midnight: none of Monday's time is in them.
    assert!((done(&before, "day") - 1800.0).abs() < 90.0, "{}", done(&before, "day"));
    app.finish().await;
}

#[tokio::test]
async fn goals_belong_to_their_owner_alone() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut eve = person(&app, "Eve").await;
    let mut chain = Chain::default();
    chain.editing("ada/secret-goal-project", now() - 3600.0, now() - 3000.0);
    send(&app, &ada.token, &mut chain).await;
    assert_eq!(set(&mut ada, "day", Some("ada/secret-goal-project"), 30).await.status, StatusCode::OK);

    assert_eq!(app.api(Method::GET, "/api/app/goals", None, None).await.status, StatusCode::UNAUTHORIZED);
    // An editor or tracker token is no way in.
    assert_eq!(app.api(Method::GET, "/api/app/goals", None, Some(&ada.token)).await.status, StatusCode::UNAUTHORIZED);
    let theirs = eve.read("/api/app/goals").await;
    assert_eq!((&theirs["goals"], &theirs["projects"]), (&json!([]), &json!([])));
    assert_eq!(set(&mut eve, "day", Some("ada/secret-goal-project"), 30).await.status, StatusCode::BAD_REQUEST);
    let id = ada.read("/api/app/goals").await["goals"][0]["id"].as_i64().unwrap();
    assert_eq!(eve.send("/api/app/goals/delete", json!({ "id": id })).await.status, StatusCode::NOT_FOUND);
    assert_eq!(ada.read("/api/app/goals").await["goals"].as_array().unwrap().len(), 1);

    // Never on a public profile.
    app.exec(&format!("UPDATE users SET is_public = TRUE WHERE id = {}", ada.id)).await;
    let public = app.api(Method::GET, "/api/app/profile?username=ada", None, None).await;
    assert!(!public.body.contains("goal\"") && !public.body.contains("target_s"), "{}", public.body);

    for (period, minutes) in [("year", 30), ("day", 0), ("day", 1441), ("week", 10081)] {
        assert_eq!(set(&mut ada, period, None, minutes).await.status, StatusCode::BAD_REQUEST, "{period} {minutes}");
    }
    let wrong = ada.send("/api/app/goals/delete", json!({ "id": id, "csrf": "no" })).await;
    assert!(wrong.status.is_client_error(), "{}", wrong.status);
    for n in 1..10 {
        app.exec(&format!("INSERT INTO goals (user_id, period, project, target_secs) VALUES ({}, 'day', 'p{n}', 60)", ada.id)).await;
    }
    assert_eq!(set(&mut ada, "week", None, 30).await.status, StatusCode::CONFLICT);
    assert_eq!(set(&mut ada, "day", Some("ada/secret-goal-project"), 45).await.status, StatusCode::OK, "changing one is not adding one");
    assert_eq!(ada.send("/api/app/goals/delete", json!({ "id": id })).await.status, StatusCode::OK);
    app.finish().await;
}

#[tokio::test]
async fn languages_months_days_off_and_history() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    app.exec(&format!("UPDATE users SET timezone = '{}' WHERE id = {}", midday_zone(), ada.id)).await;
    let t = now();
    let mut chain = Chain::default();
    chain.editing("ada/game", t - 2.0 * 3600.0, t - 3600.0);
    send(&app, &ada.token, &mut chain).await;
    // An editor reported Rust for the first half and Go after, a report a minute.
    for (from, to, language) in [(7200, 5400, "Rust"), (5400, 3600, "Go")] {
        app.exec(&format!(
            "INSERT INTO heartbeats (user_id, time, entity_hash, language)
             SELECT {}, s, '{language}' || s, '{language}' FROM generate_series({}, {}, 60) s",
            ada.id,
            t as i64 - from,
            t as i64 - to - 60
        ))
        .await;
    }

    for (period, languages, minutes) in [("day", json!([]), 30), ("day", json!(["Rust"]), 30), ("week", json!(["Go", "Rust"]), 60), ("month", json!([]), 600), ("month", json!(["Rust"]), 60)] {
        let r = ada.send("/api/app/goals", json!({ "period": period, "languages": languages, "target_minutes": minutes })).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    }
    let list = ada.read("/api/app/goals").await;
    assert_eq!(list["languages"], json!(["Go", "Rust"]));
    let dash = ada.read("/api/app/dashboard").await;
    let shown = |name: &str| dash["languages"].as_array().unwrap().iter().find(|l| l["name"] == name).unwrap()["seconds"].as_f64().unwrap();
    let goals = list["goals"].as_array().unwrap();
    assert_eq!(goals.len(), 5);
    let find = |period: &str, languages: Value| goals.iter().find(|g| g["period"] == period && g["languages"] == languages).unwrap();
    close(&find("day", json!(["Rust"]))["done_s"], shown("Rust"));
    close(&find("week", json!(["Go", "Rust"]))["done_s"], shown("Rust") + shown("Go"));
    close(&find("month", json!(["Rust"]))["done_s"], shown("Rust"));
    close(&find("month", json!([]))["done_s"], dash["today"]["counted_s"].as_f64().unwrap());

    // Days off: only a daily goal has them, and they stay when the target changes.
    for (period, off) in [("week", json!([1])), ("day", json!([0])), ("day", json!([1, 2, 3, 4, 5, 6, 7]))] {
        assert_eq!(ada.send("/api/app/goals", json!({ "period": period, "days_off": off, "target_minutes": 5 })).await.status, StatusCode::BAD_REQUEST);
    }
    ada.write("/api/app/goals", json!({ "period": "day", "days_off": [6, 7, 6], "target_minutes": 30 })).await;
    ada.write("/api/app/goals", json!({ "period": "day", "target_minutes": 20 })).await;
    let list = ada.read("/api/app/goals").await;
    assert_eq!((&list["goals"][0]["days_off"], &list["goals"][0]["target_s"]), (&json!([6, 7]), &json!(1200)));

    // History: nothing before the goals were made, then hits, misses and days off.
    let history = ada.read("/api/app/goals/history").await;
    assert!(history["goals"].as_array().unwrap().iter().all(|g| g["periods"] == json!([])), "{history}");
    app.exec("UPDATE goals SET created_at = now() - interval '400 days'").await;
    let yesterday = Utc::now().date_naive() - Days::new(1);
    app.exec(&format!("INSERT INTO user_days (user_id, day, project, class, seconds) VALUES ({}, '{yesterday}', 'ada/game', 'editing', 5000)", ada.id)).await;
    let history = ada.read("/api/app/goals/history").await;
    let all = |period: &str| history["goals"].as_array().unwrap().iter().find(|g| g["period"] == period && g["languages"] == json!([])).unwrap();
    let days = all("day")["periods"].as_array().unwrap();
    assert_eq!((days.len(), all("month")["periods"].as_array().unwrap().len()), (30, 12));
    for d in days {
        let date: chrono::NaiveDate = d["from"].as_str().unwrap().parse().unwrap();
        let expected = if date.weekday().number_from_monday() > 5 {
            "off"
        } else if d["done_s"].as_f64().unwrap() >= 1200.0 {
            "hit"
        } else {
            "miss"
        };
        assert_eq!(d["result"], expected, "{d}");
    }
    assert_eq!(days[29]["done_s"].as_f64(), Some(5000.0));
    assert_eq!(days[0]["result"].as_str().unwrap() == "hit", false);
    let export = ada.get("/settings/export").await.json();
    assert_eq!(export["goals"][0]["days_off"], json!([6, 7]));
    // The week's recap leaves monthly goals out.
    let week = ada.read("/api/app/week").await;
    assert_eq!(week["goals"].as_array().unwrap().len(), 3);
    app.finish().await;
}

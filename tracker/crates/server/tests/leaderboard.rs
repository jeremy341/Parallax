mod common;

use chrono::{Datelike, Days, Utc};
use common::{user_id, TestApp};
use parallax_server::{accounts, leaderboard::{self, Period}};
use parallax_server::streak;
use axum::http::StatusCode;

async fn user(app: &TestApp, name: &str, public: bool, trust: &str, tz: &str) -> i64 {
    let c = app.st.pool.get().await.unwrap();
    c.query_one(
        "INSERT INTO users (hca_sub, username, is_public, trust, timezone) VALUES ($1, $1, $2, $3, $4) RETURNING id",
        &[&name, &public, &trust, &tz],
    )
    .await
    .unwrap()
    .get(0)
}

async fn day(app: &TestApp, user_id: i64, days_ago: u64, class: &str, seconds: f64) {
    let today = Utc::now().date_naive();
    let d = today.checked_sub_days(Days::new(days_ago)).unwrap();
    let c = app.st.pool.get().await.unwrap();
    c.execute(
        "INSERT INTO user_days (user_id, day, project, class, seconds) VALUES ($1, $2, 'o/p', $3, $4)",
        &[&user_id, &d, &class, &seconds],
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn leaderboards_rank_public_focus_time_only() {
    let app = TestApp::new().await;
    let ada = user(&app, "ada", true, "unscored", "UTC").await;
    let bob = user(&app, "bob", true, "trusted", "UTC").await;
    let eve = user(&app, "eve", false, "unscored", "UTC").await;
    let mal = user(&app, "mal", true, "banned", "UTC").await;
    let odd = user(&app, "odd", true, "unscored", "Not/AZone").await;
    day(&app, ada, 0, "typing", 1200.0).await;
    day(&app, ada, 3, "editing", 3000.0).await;
    day(&app, bob, 0, "editing", 1800.0).await;
    day(&app, bob, 0, "agent", 99999.0).await;
    day(&app, bob, 9, "editing", 99999.0).await;
    day(&app, eve, 0, "typing", 5000.0).await;
    day(&app, mal, 0, "typing", 5000.0).await;
    day(&app, odd, 0, "typing", 600.0).await;

    let c = app.st.pool.get().await.unwrap();
    let today = leaderboard::top(&c, Period::Today, 10).await.unwrap();
    let names: Vec<_> = today.iter().map(|e| (e.rank, e.username.as_str(), e.seconds)).collect();
    assert_eq!(names, vec![(1, "bob", 1800.0), (2, "ada", 1200.0), (3, "odd", 600.0)]);

    let week = leaderboard::top(&c, Period::Week, 10).await.unwrap();
    let names: Vec<_> = week.iter().map(|e| (e.username.as_str(), e.seconds)).collect();
    assert_eq!(names, vec![("ada", 4200.0), ("bob", 1800.0), ("odd", 600.0)]);
    drop(c);
    app.finish().await;
}

#[tokio::test]
async fn streak_counts_days_with_fifteen_minutes() {
    let app = TestApp::new().await;
    let ada = user(&app, "ada", true, "unscored", "UTC").await;
    day(&app, ada, 1, "typing", 600.0).await;
    day(&app, ada, 1, "reading", 300.0).await;
    day(&app, ada, 2, "editing", 900.0).await;
    day(&app, ada, 3, "agent", 5000.0).await;
    let c = app.st.pool.get().await.unwrap();
    let today = Utc::now().date_naive();
    assert_eq!(streak::current(&c, ada, today).await.unwrap(), 2);
    drop(c);
    app.finish().await;
}

#[tokio::test]
async fn leaderboard_windows_use_utc_days_for_every_account_timezone() {
    let app = TestApp::new().await;
    let west = user(&app, "west", true, "unscored", "Etc/GMT+12").await;
    let east = user(&app, "east", true, "unscored", "Pacific/Kiritimati").await;
    let instant = Utc::now();
    let today = instant.date_naive();
    let west_tz: chrono_tz::Tz = "Etc/GMT+12".parse().unwrap();
    let east_tz: chrono_tz::Tz = "Pacific/Kiritimati".parse().unwrap();
    let west_today = instant.with_timezone(&west_tz).date_naive();
    let east_today = instant.with_timezone(&east_tz).date_naive();
    let c = app.st.pool.get().await.unwrap();
    for (id, local) in [(west, west_today), (east, east_today)] {
        c.execute("INSERT INTO user_days (user_id, day, project, class, seconds) VALUES ($1, $2, 'o/p', 'typing', 900)", &[&id, &today]).await.unwrap();
        if local != today {
            c.execute("INSERT INTO user_days (user_id, day, project, class, seconds) VALUES ($1, $2, 'o/p', 'typing', 3000)", &[&id, &local]).await.unwrap();
        }
    }
    let top = leaderboard::top(&c, Period::Today, 10).await.unwrap();
    assert_eq!(top.iter().map(|e| (e.username.as_str(), e.seconds)).collect::<Vec<_>>(), [("west", 900.0), ("east", 900.0)]);
    drop(c);
    app.finish().await;
}

#[tokio::test]
async fn making_a_profile_private_removes_it_from_the_cached_dashboard_board() {
    let app = TestApp::new().await;
    let mut owner = app.browser();
    owner.sign_in("Ada", "ada@example.test").await;
    let ada = user_id(&app, "ada").await;
    day(&app, ada, 0, "editing", 900.0).await;

    let mut viewer = app.browser();
    viewer.sign_in("Viewer", "viewer@example.test").await;
    let before = viewer.get("/api/app/leaderboard").await;
    assert!(before.body.contains(r#""username":"ada""#), "the public profile should be cached on the board");

    let csrf = owner.csrf().await;
    let saved = owner.post("/settings/profile", &[("csrf", &csrf), ("username", "ada"), ("timezone", "UTC")]).await;
    assert_eq!(saved.status, StatusCode::SEE_OTHER, "{}", saved.body);

    let after = viewer.get("/api/app/leaderboard").await;
    assert!(!after.body.contains(r#""username":"ada""#), "the private profile remained in the board cache");
    app.finish().await;
}

#[tokio::test]
async fn changing_trust_invalidates_the_cached_dashboard_board() {
    let app = TestApp::new().await;
    let mut admin = app.browser();
    admin.sign_in("Robin Person", "robin@example.test").await;
    accounts::grant(&app.st.pool, None, "robin", "admin", "test").await.unwrap();
    let ada = user(&app, "ada", true, "unscored", "UTC").await;
    day(&app, ada, 0, "editing", 900.0).await;
    let before = admin.get("/api/app/leaderboard").await;
    assert!(before.body.contains(r#""username":"ada""#), "the public participant should be in the cached board");

    let csrf = admin.csrf().await;
    let saved = admin.post("/staff/review/@ada/trust", &[("csrf", &csrf), ("trust", "banned"), ("reason", "policy test")]).await;
    assert!(saved.status.is_redirection(), "{} {}", saved.status, saved.body);
    let after = admin.get("/api/app/leaderboard").await;
    assert!(!after.body.contains(r#""username":"ada""#), "the trust change must invalidate the cached board");
    app.finish().await;
}

#[tokio::test]
async fn month_and_language_boards_and_finding_a_person() {
    let app = TestApp::new().await;
    let mut viewer = common::review::person(&app, "Viewer").await;
    let ada = user(&app, "ada", true, "unscored", "UTC").await;
    let bob = user(&app, "bobby", true, "unscored", "UTC").await;
    let eve = user(&app, "eve", false, "unscored", "UTC").await;
    let now = parallax_server::util::now() as i64;
    let midnight = now - now % 86_400;
    // A stretch early today, or ending now just after midnight.
    let start = midnight.max(now - 3600);
    for (id, name, seconds, language) in [(ada, "ada", 1800, "Rust"), (bob, "bobby", 600, "Rust"), (eve, "eve", 900, "Rust")] {
        let start = start - 7200;
        day(&app, id, 0, "editing", f64::from(seconds)).await;
        app.exec(&format!("INSERT INTO devices (user_id, token_hash, name, os) VALUES ({id}, '{name}', 'x', 'linux')")).await;
        app.exec(&format!("INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule)
                           SELECT id, {id}, {start}, {start} + {seconds}, 'o/p', 'editing', 'parallax_1' FROM devices WHERE user_id = {id}")).await;
        app.exec(&format!("INSERT INTO heartbeats (user_id, time, entity_hash, language) SELECT {id}, s, '{name}' || s, '{language}' FROM generate_series({start}, {start} + {seconds} - 60, 60) s")).await;
    }
    // Before this month: on no board.
    day(&app, bob, 40, "editing", 90_000.0).await;

    let month = viewer.read("/api/app/leaderboard?period=month").await;
    assert_eq!(month[0]["username"], "ada");
    assert_eq!((month.as_array().unwrap().len(), month[1]["counted_s"].as_f64()), (2, Some(600.0)));
    let found = viewer.read("/api/app/leaderboard?period=month&find=BOB").await;
    assert_eq!((found.as_array().unwrap().len(), found[0]["rank"].as_u64(), found[0]["username"].as_str()), (1, Some(2), Some("bobby")));
    assert_eq!(viewer.read("/api/app/leaderboard?find=eve").await.as_array().unwrap().len(), 0, "private");

    // Stretches two hours back may fall on yesterday, which the month holds except on its first day.
    let today = Utc::now().date_naive();
    if today.day() > 1 || now % 86_400 >= 7200 {
        assert_eq!(viewer.read("/api/app/leaderboard/languages?period=month").await, serde_json::json!(["Rust"]));
        let rust = viewer.read("/api/app/leaderboard?period=month&language=Rust").await;
        let rows: Vec<_> = rust.as_array().unwrap().iter().map(|l| (l["username"].as_str().unwrap(), l["counted_s"].as_f64().unwrap())).collect();
        assert_eq!(rows, [("ada", 1800.0), ("bobby", 600.0)]);
        assert_eq!(viewer.read("/api/app/leaderboard?period=month&language=Rust&find=bob").await[0]["rank"], 2);
    }
    assert_eq!(viewer.read("/api/app/leaderboard?period=month&language=Go").await, serde_json::json!([]));
    assert_eq!(viewer.get("/api/app/leaderboard?language=Rust").await.status, StatusCode::BAD_REQUEST);
    assert_eq!(app.api(axum::http::Method::GET, "/api/app/leaderboard/languages", None, None).await.status, StatusCode::UNAUTHORIZED);
    app.finish().await;
}

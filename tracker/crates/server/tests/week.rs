mod common;

use axum::http::{Method, StatusCode};
use chrono::{NaiveDate, TimeZone};
use chrono_tz::Tz;
use common::review::{person, Person};
use common::TestApp;
use parallax_server::api::week::{week, Week};

const AUCKLAND: Tz = chrono_tz::Pacific::Auckland;
const LONDON: Tz = chrono_tz::Europe::London;

fn d(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

/// A local time of day, as Unix seconds.
fn at(tz: Tz, day: &str, hour: u32, minute: u32) -> f64 {
    tz.from_local_datetime(&d(day).and_hms_opt(hour, minute, 0).unwrap()).earliest().unwrap().timestamp() as f64
}

async fn counted(app: &TestApp, user: i64, day: &str, project: &str, class: &str, seconds: f64) {
    app.exec(&format!("INSERT INTO user_days (user_id, day, project, class, seconds) VALUES ({user}, '{day}', '{project}', '{class}', {seconds})")).await;
}

async fn read(app: &TestApp, p: &Person<'_>, tz: Tz, day: &str, now: f64) -> Week {
    week(&app.st, p.id, tz, d(day), now).await.unwrap()
}

#[tokio::test]
async fn a_running_week_is_set_beside_the_same_days_of_the_one_before() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    // The week before: Monday and Wednesday count, Thursday is past the same point and does not.
    counted(&app, ada.id, "2026-06-01", "ada/game", "editing", 3600.0).await;
    counted(&app, ada.id, "2026-06-03", "ada/tool", "testing", 1800.0).await;
    counted(&app, ada.id, "2026-06-04", "ada/tool", "editing", 9000.0).await;
    // This week: two equal days, unassigned time that outweighs the project, agent runtime, and a few seconds.
    counted(&app, ada.id, "2026-06-08", "ada/game", "editing", 1200.0).await;
    counted(&app, ada.id, "2026-06-08", "", "terminal", 2400.0).await;
    counted(&app, ada.id, "2026-06-09", "", "terminal", 3600.0).await;
    counted(&app, ada.id, "2026-06-09", "ada/game", "agent", 50_000.0).await;
    counted(&app, ada.id, "2026-06-10", "ada/tool", "editing", 20.0).await;

    let w = read(&app, &ada, AUCKLAND, "2026-06-10", at(AUCKLAND, "2026-06-10", 12, 0)).await;
    assert_eq!((w.from, w.to, w.running, w.compared_days), (d("2026-06-08"), d("2026-06-14"), true, 3));
    assert_eq!(w.total.counted_s, 7220.0);
    assert_eq!(w.total.days_worked, 2, "twenty seconds is not a day");
    let best = w.total.best.as_ref().unwrap();
    assert_eq!((best.date, best.counted_s), (d("2026-06-08"), 3600.0), "the earlier of equals");
    assert_eq!(w.total.top.as_ref().unwrap().project, "ada/game", "time with no project is nobody's");
    let before = w.previous.as_ref().unwrap();
    assert_eq!((before.counted_s, before.days_worked), (5400.0, 2));
    assert_eq!(before.top.as_ref().unwrap().project, "ada/game");
    assert_eq!(w.days.len(), 7);
    assert_eq!(w.days[0].kinds.iter().map(|k| (k.kind.as_str(), k.seconds)).collect::<Vec<_>>(), [("editing", 1200.0), ("terminal", 2400.0)]);

    // Finished, it is set beside the whole of the week before.
    let w = read(&app, &ada, AUCKLAND, "2026-06-12", at(AUCKLAND, "2026-06-15", 0, 30)).await;
    assert_eq!((w.running, w.compared_days, w.previous.unwrap().counted_s), (false, 7, 14_400.0));
    // The week turns at local midnight on Monday, while it is still Sunday in UTC.
    let now = at(AUCKLAND, "2026-06-15", 0, 30);
    let w = read(&app, &ada, AUCKLAND, "2026-06-15", now).await;
    assert_eq!((w.from, w.running, w.compared_days, w.total.counted_s), (d("2026-06-15"), true, 1, 0.0));
    assert!(w.total.best.is_none() && w.total.top.is_none());
    assert_eq!(w.previous.unwrap().counted_s, 3600.0);
    app.finish().await;
}

#[tokio::test]
async fn a_first_week_has_nothing_to_be_compared_with() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    let now = at(AUCKLAND, "2026-06-10", 12, 0);
    let w = read(&app, &ada, AUCKLAND, "2026-06-10", now).await;
    assert!(w.first_day.is_none() && w.previous.is_none() && w.total.counted_s == 0.0 && w.streak == 0);

    counted(&app, ada.id, "2026-06-09", "ada/game", "editing", 1800.0).await;
    let w = read(&app, &ada, AUCKLAND, "2026-06-10", now).await;
    assert!(w.previous.is_none() && w.first_day == Some(d("2026-06-09")));
    // A week later it has one, which the history covers only in part.
    let w = read(&app, &ada, AUCKLAND, "2026-06-17", at(AUCKLAND, "2026-06-17", 12, 0)).await;
    assert_eq!((w.previous.unwrap().counted_s, w.first_day), (1800.0, Some(d("2026-06-09"))));
    // An early day of that week is before the history began: there is still nothing to compare with.
    let w = read(&app, &ada, AUCKLAND, "2026-06-15", at(AUCKLAND, "2026-06-15", 12, 0)).await;
    assert!(w.previous.is_none());
    app.finish().await;
}

#[tokio::test]
async fn the_streak_is_as_the_week_ended_or_as_it_is_now() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    for day in ["2026-06-11", "2026-06-12", "2026-06-13"] {
        counted(&app, ada.id, day, "ada/game", "editing", 900.0).await;
    }
    // Sunday stayed short, so the week ended with no streak.
    counted(&app, ada.id, "2026-06-14", "ada/game", "editing", 600.0).await;
    let now = at(AUCKLAND, "2026-06-17", 12, 0);
    assert_eq!(read(&app, &ada, AUCKLAND, "2026-06-12", now).await.streak, 0);
    counted(&app, ada.id, "2026-06-14", "ada/tool", "editing", 300.0).await;
    assert_eq!(read(&app, &ada, AUCKLAND, "2026-06-12", now).await.streak, 4);
    // On Monday, a quiet today keeps it.
    assert_eq!(read(&app, &ada, AUCKLAND, "2026-06-15", at(AUCKLAND, "2026-06-15", 8, 0)).await.streak, 4);
    app.finish().await;
}

#[tokio::test]
async fn goals_are_measured_as_they_are_set_now() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    for (day, project, seconds) in [("2026-06-08", "ada/game", 7200.0), ("2026-06-09", "ada/tool", 3600.0), ("2026-06-10", "ada/game", 1800.0)] {
        counted(&app, ada.id, day, project, "editing", seconds).await;
    }
    let goal = |period: &str, project: &str, target: i64, made: &str| {
        format!("INSERT INTO goals (user_id, period, project, target_secs, created_at) VALUES ({}, '{period}', {project}, {target}, '{made}+12')", ada.id)
    };
    app.exec(&goal("week", "NULL", 36_000, "2026-05-01 09:00")).await;
    // Made on the Tuesday: said so, and measured over the whole week all the same.
    app.exec(&goal("day", "NULL", 3600, "2026-06-09 09:00")).await;
    app.exec(&goal("day", "'ada/game'", 3600, "2026-05-01 09:00")).await;

    let w = read(&app, &ada, AUCKLAND, "2026-06-10", at(AUCKLAND, "2026-06-10", 12, 0)).await;
    let find = |w: &Week, period: &str, project: Option<&str>| {
        let g = w.goals.iter().find(|g| g.period == period && g.project.as_deref() == project).unwrap();
        (g.done_s, g.reached_days, g.made)
    };
    assert_eq!(find(&w, "week", None), (12_600.0, 0, None));
    assert_eq!(find(&w, "day", None), (12_600.0, 2, Some(d("2026-06-09"))));
    assert_eq!(find(&w, "day", Some("ada/game")), (9000.0, 1, None));

    app.exec(&format!("UPDATE goals SET target_secs = 1800 WHERE user_id = {} AND period = 'day'", ada.id)).await;
    let w = read(&app, &ada, AUCKLAND, "2026-06-10", at(AUCKLAND, "2026-06-10", 12, 0)).await;
    assert_eq!((find(&w, "day", None).1, find(&w, "day", Some("ada/game")).1), (3, 2));

    // A week that was over before a goal was made has no word on it.
    let w = read(&app, &ada, AUCKLAND, "2026-06-03", at(AUCKLAND, "2026-06-10", 12, 0)).await;
    assert_eq!((w.goals.len(), w.later_goals), (2, 1));
    app.finish().await;
}

#[tokio::test]
async fn today_is_cut_at_local_midnight_when_the_clocks_change() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    let device: i64 = app.st.pool.get().await.unwrap().query_one("SELECT id FROM devices WHERE user_id = $1", &[&ada.id]).await.unwrap().get(0);
    let span = |from: f64| {
        format!(
            "INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule) VALUES ({device}, {}, {from}, {}, 'ada/game', 'editing', 'parallax_1')",
            ada.id,
            from + 600.0
        )
    };
    // London goes to summer time on Sunday 29 March 2026. Ten minutes late on Saturday, and twice late on Sunday.
    for from in [at(LONDON, "2026-03-28", 23, 40), at(LONDON, "2026-03-29", 0, 10), at(LONDON, "2026-03-29", 23, 40)] {
        app.exec(&span(from)).await;
    }
    let w = read(&app, &ada, LONDON, "2026-03-29", at(LONDON, "2026-03-29", 23, 55)).await;
    assert_eq!((w.from, w.compared_days, w.days[6].counted_s), (d("2026-03-23"), 7, 1200.0));
    app.finish().await;
}

#[tokio::test]
async fn a_week_is_its_owners_alone() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut eve = person(&app, "Eve").await;
    counted(&app, ada.id, "2026-06-08", "ada/secret", "editing", 3600.0).await;

    let mine = ada.read("/api/app/week?week=2026-06-10").await;
    assert_eq!((mine["from"].as_str(), mine["total"]["counted_s"].as_f64()), (Some("2026-06-08"), Some(3600.0)));
    let theirs = eve.get("/api/app/week?week=2026-06-10").await;
    assert_eq!(theirs.status, StatusCode::OK);
    assert!(!theirs.body.contains("ada/secret") && theirs.json()["total"]["counted_s"] == 0.0, "{}", theirs.body);
    assert_eq!(app.api(Method::GET, "/api/app/week", None, None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(app.api(Method::GET, "/api/app/week", None, Some(&ada.token)).await.status, StatusCode::UNAUTHORIZED);
    for bad in ["last", "9999-01-01", "1969-12-31"] {
        assert_eq!(ada.get(&format!("/api/app/week?week={bad}")).await.status, StatusCode::BAD_REQUEST, "{bad}");
    }
    app.finish().await;
}

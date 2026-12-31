mod common;

use axum::http::StatusCode;
use common::{upload, user_id, Chain, TestApp};
use parallax_core::{
    credit::Rule,
    event::{Class, Event, Kind},
};
use parallax_server::{
    credit::{rebuild_all, rebuild_stale, rebuild_user},
    db,
    util::now,
};

const DAY: f64 = 86_400.0;

fn heartbeat(chain: &mut Chain, at: f64) {
    chain.push(
        at,
        Some("ada/site"),
        Kind::Heartbeat {
            at,
            editor: Some("vscode".into()),
            language: None,
            category: None,
            path: Some("src/main.rs".into()),
            write: true,
            ai_lines: None,
            human_lines: Some(4),
        },
    );
}

#[tokio::test]
async fn an_upgrade_keeps_historical_credit_and_counts_only_the_new_part_of_a_crossing_gap() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada Lovelace", "ada@example.com").await;
    app.exec("UPDATE users SET timezone = 'UTC' WHERE username = 'ada'")
        .await;
    let token = ada.pair("ada-laptop").await;
    let yesterday = (now() / DAY).floor() * DAY - DAY + 36_000.0;
    let mut chain = Chain::default();
    chain.editing("ada/site", yesterday, yesterday + 120.0);
    heartbeat(&mut chain, yesterday + 400.0);
    heartbeat(&mut chain, yesterday + 465.0);
    let rows = chain.take();
    let events: Vec<Event> = rows
        .iter()
        .cloned()
        .map(serde_json::from_value)
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(upload(&app, &token, rows).await.status, StatusCode::OK);

    // Restore the preceding schema and seed its actual V9 materialization before
    // running the real migration in this test's isolated database schema.
    let user = user_id(&app, "ada").await;
    let mut c = app.st.pool.get().await.unwrap();
    let dev: i64 = c
        .query_one("SELECT id FROM devices WHERE user_id = $1", &[&user])
        .await
        .unwrap()
        .get(0);
    let tx = c.transaction().await.unwrap();
    tx.batch_execute("ALTER TABLE users DROP COLUMN v10_effective_from, DROP COLUMN v11_effective_from, DROP COLUMN p1_effective_from; DELETE FROM schema_migrations WHERE version IN (19, 21, 31)").await.unwrap();
    tx.execute("DELETE FROM spans WHERE user_id = $1", &[&user])
        .await
        .unwrap();
    for span in Rule::V9.apply(&events) {
        tx.execute(
            "INSERT INTO spans (device_id,user_id,start_ts,end_ts,project,class,rule) VALUES ($1,$2,$3,$4,$5,$6,$7)",
            &[&dev, &user, &span.start, &span.end, &span.project, &span.class.as_str(), &Rule::V9.name()],
        ).await.unwrap();
    }
    rebuild_all(&tx, user, chrono_tz::UTC).await.unwrap();
    tx.execute(
        "UPDATE users SET credit_revision = 9 WHERE id = $1",
        &[&user],
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    assert_eq!(db::migrate(&app.st.pool).await.unwrap(), [19, 21, 31]);
    let boundary = || async {
        c.query_one(
            "SELECT p1_effective_from FROM users WHERE id = $1",
            &[&user],
        )
        .await
        .unwrap()
        .get::<_, f64>(0)
    };
    let cutover = boundary().await;
    assert!(cutover <= now() && cutover > yesterday + 465.0);
    assert_eq!(rebuild_stale(&app.st.pool).await.unwrap(), 1);
    let d = ada.get("/api/app/dashboard").await.json();
    assert_eq!(d["days"][28]["counted_s"], 120.0);
    assert_eq!(d["all_time_counted_s"], 120.0);

    // There was no newer upload yet; old queued activity still reaches the
    // raw event stream and can be compared, but cannot backfill official time.
    heartbeat(&mut chain, yesterday + 530.0);
    assert_eq!(
        upload(&app, &token, chain.take()).await.status,
        StatusCode::OK
    );
    let replay = ada
        .get(&format!(
            "/api/app/settings/tracking-comparison?date={}&rule=v9",
            parallax_server::credit::local_day(chrono_tz::UTC, yesterday)
        ))
        .await
        .json();
    assert_eq!(replay["counted_s"], 120.0);
    assert_eq!(replay["current_s"], 150.0, "the input and the 30 s after it; queued heartbeats alone add nothing");
    // Open a measured editor window that straddles the cutover. The focus
    // change alone credits nothing; the later presence sample adds its new side.
    let new = cutover.ceil() + 20.0;
    chain.push(new - 60.0, Some("ada/site"), Kind::Focus { class: Class::Editor, app: None });
    assert_eq!(
        upload(&app, &token, chain.take()).await.status,
        StatusCode::OK
    );
    assert_eq!(
        ada.get("/api/app/dashboard").await.json()["all_time_counted_s"],
        120.0
    );

    chain.push(new, None, Kind::Present { input: Some("fffffffffffffff".into()) });
    assert_eq!(
        upload(&app, &token, chain.take()).await.status,
        StatusCode::OK
    );
    // Verify even an explicit rebuild and subsequent migration rerun preserve
    // both halves after an incremental upload that looks back across the cut.
    rebuild_user(&app.st.pool, user).await.unwrap();
    assert!(db::migrate(&app.st.pool).await.unwrap().is_empty());
    assert_eq!(boundary().await, cutover);
    let dashboard = ada.get("/api/app/dashboard").await.json();
    let project = ada.get("/api/app/project?name=ada%2Fsite").await.json();
    let total = 120.0 + (new - cutover);
    assert_eq!(dashboard["days"][28]["counted_s"], 120.0);
    assert!((dashboard["all_time_counted_s"].as_f64().unwrap() - total).abs() < 1e-6);
    assert!((project["total_counted_s"].as_f64().unwrap() - total).abs() < 1e-6);
    let spans = c
        .query(
            "SELECT start_ts,end_ts,rule FROM spans WHERE user_id = $1 ORDER BY start_ts",
            &[&user],
        )
        .await
        .unwrap();
    assert!(spans
        .iter()
        .filter(|r| r.get::<_, String>(2) == Rule::V9.name())
        .all(|r| r.get::<_, f64>(1) <= cutover));
    let current = spans
        .iter()
        .filter(|r| r.get::<_, String>(2) == Rule::CURRENT.name())
        .collect::<Vec<_>>();
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].get::<_, f64>(0), cutover);
    assert_eq!(current[0].get::<_, f64>(1), new);
    assert_eq!(
        c.query_one("SELECT count(*) FROM events WHERE device_id = $1", &[&dev])
            .await
            .unwrap()
            .get::<_, i64>(0),
        events.len() as i64 + 3
    );
    drop(c);
    app.finish().await;
}

/// An account counted under V10 keeps every total it had when a later rule starts, whatever is rebuilt or uploaded late,
/// and the later rule counts only what comes after.
#[tokio::test]
async fn an_upgrade_from_v10_leaves_its_totals_alone() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada Lovelace", "ada@example.com").await;
    app.exec("UPDATE users SET timezone = 'UTC' WHERE username = 'ada'").await;
    let token = ada.pair("ada-laptop").await;
    let yesterday = (now() / DAY).floor() * DAY - DAY + 36_000.0;
    let mut chain = Chain::default();
    let busy = || Kind::Present { input: Some("f".repeat(15)) };
    // Ten minutes of input in an agent window with no prompt or agent: V10 and parallax_1 both count all of it.
    chain.push(yesterday, Some("ada/site"), Kind::Focus { class: Class::AgentTerminal, app: None });
    for m in 1..=10 {
        chain.push(yesterday + 60.0 * f64::from(m), None, busy());
    }
    let rows = chain.take();
    let events: Vec<Event> = rows.iter().cloned().map(serde_json::from_value).collect::<Result<_, _>>().unwrap();
    assert_eq!(upload(&app, &token, rows).await.status, StatusCode::OK);
    assert_eq!(ada.get("/api/app/dashboard").await.json()["all_time_counted_s"], 600.0, "an account made since the migration counts under the current rule from its start");

    // Put back what the server before V11 had stored for this account.
    let user = user_id(&app, "ada").await;
    let mut c = app.st.pool.get().await.unwrap();
    let dev: i64 = c.query_one("SELECT id FROM devices WHERE user_id = $1", &[&user]).await.unwrap().get(0);
    let tx = c.transaction().await.unwrap();
    tx.batch_execute("ALTER TABLE users DROP COLUMN v11_effective_from, DROP COLUMN p1_effective_from; DELETE FROM schema_migrations WHERE version IN (21, 31); DELETE FROM spans").await.unwrap();
    for span in Rule::V10.apply(&events) {
        tx.execute(
            "INSERT INTO spans (device_id,user_id,start_ts,end_ts,project,class,rule) VALUES ($1,$2,$3,$4,$5,$6,$7)",
            &[&dev, &user, &span.start, &span.end, &span.project, &span.class.as_str(), &Rule::V10.name()],
        )
        .await
        .unwrap();
    }
    rebuild_all(&tx, user, chrono_tz::UTC).await.unwrap();
    tx.execute("UPDATE users SET credit_revision = 15 WHERE id = $1", &[&user]).await.unwrap();
    tx.commit().await.unwrap();

    assert_eq!(db::migrate(&app.st.pool).await.unwrap(), [21, 31]);
    let cutover: f64 = c.query_one("SELECT p1_effective_from FROM users WHERE id = $1", &[&user]).await.unwrap().get(0);
    assert!(cutover <= now() && cutover > yesterday + 600.0);
    assert_eq!(rebuild_stale(&app.st.pool).await.unwrap(), 1, "the new revision rebuilds the account");
    let totals = |d: serde_json::Value| (d["days"][28]["counted_s"].as_f64().unwrap(), d["all_time_counted_s"].as_f64().unwrap());
    assert_eq!(totals(ada.get("/api/app/dashboard").await.json()), (600.0, 600.0));

    // Yesterday's activity that arrives late is kept for comparisons and changes no total.
    for m in 11..=20 {
        chain.push(yesterday + 60.0 * f64::from(m), None, busy());
    }
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    assert_eq!(totals(ada.get("/api/app/dashboard").await.json()), (600.0, 600.0));
    let day = parallax_server::credit::local_day(chrono_tz::UTC, yesterday);
    let compared = ada.get(&format!("/api/app/settings/tracking-comparison?date={day}&rule=v10")).await.json();
    assert_eq!((compared["counted_s"].as_f64(), compared["current_s"].as_f64()), (Some(1200.0), Some(1200.0)));

    // A terminal minute across the cutover adds only its part after it, under the current rule.
    let new = cutover.ceil() + 20.0;
    chain.push(new - 60.0, Some("ada/site"), Kind::Focus { class: Class::Terminal, app: None });
    chain.push(new, None, busy());
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    rebuild_user(&app.st.pool, user).await.unwrap();
    let (before, all) = totals(ada.get("/api/app/dashboard").await.json());
    assert_eq!(before, 600.0);
    assert!((all - 600.0 - (new - cutover)).abs() < 1e-6, "{all}");
    let stored = c.query("SELECT rule, min(start_ts), max(end_ts) FROM spans WHERE user_id = $1 GROUP BY rule ORDER BY rule", &[&user]).await.unwrap();
    let stored: Vec<(String, f64, f64)> = stored.iter().map(|r| (r.get(0), r.get(1), r.get(2))).collect();
    assert_eq!(stored, [("credit_v10".into(), yesterday, yesterday + 600.0), (Rule::CURRENT.name().into(), cutover, new)]);
    drop(c);
    app.finish().await;
}

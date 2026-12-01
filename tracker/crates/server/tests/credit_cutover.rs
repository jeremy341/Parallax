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
    tx.batch_execute("ALTER TABLE users DROP COLUMN v10_effective_from; DELETE FROM schema_migrations WHERE version = 19").await.unwrap();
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

    assert_eq!(db::migrate(&app.st.pool).await.unwrap(), [19]);
    let boundary = || async {
        c.query_one(
            "SELECT v10_effective_from FROM users WHERE id = $1",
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
    assert_eq!(replay["current_s"], 120.0, "queued heartbeats alone do not add current credit");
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
        .filter(|r| r.get::<_, String>(2) == Rule::V10.name())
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

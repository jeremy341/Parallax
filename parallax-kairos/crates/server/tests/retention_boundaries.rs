mod common;
use axum::http::{Method, StatusCode};
use common::{project_id, upload, user_id, Chain, TestApp};
use parallax_core::event::{Class, Kind};
use parallax_server::{accounting, credit, util::now};
use serde_json::json;

async fn retained_total(app: &TestApp, uid: i64, cut: f64) -> f64 {
    app.st
        .pool
        .get()
        .await
        .unwrap()
        .query_one("SELECT COALESCE(sum(end_ts-GREATEST(start_ts,$2)),0)::float8 FROM spans WHERE user_id=$1 AND end_ts>$2", &[&uid, &cut])
        .await
        .unwrap()
        .get(0)
}

#[tokio::test]
async fn boundary_checkpoint_preserves_long_lived_focus_without_expired_raw_history_or_rollups() {
    let app = TestApp::new().await;
    let mut owner = app.browser();
    owner.sign_in("Ada", "ada@example.com").await;
    let token = owner.pair("laptop").await;
    let uid = user_id(&app, "ada").await;
    let project = project_id("ada/work");
    let cut = (now() / 86400.0).floor() * 86400.0 - 29.0 * 86400.0;
    let mut chain = Chain::default();
    chain.push(cut - 4.0 * 86400.0, Some(&project), Kind::Focus { class: Class::Editor });
    chain.prompt(cut - 86400.0, Some(&project), "codex");
    chain.reply(cut - 86400.0 + 60.0, Some(&project), "codex");
    for i in -2..=10 {
        chain.push(cut + f64::from(i) * 60.0, None, Kind::Present { input: None });
    }
    let r = upload(&app, &token, chain.take()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let expected = retained_total(&app, uid, cut).await;
    assert!(expected >= 599.0, "{expected}");
    let csrf = owner.csrf().await;
    let r = owner.json("/api/app/privacy", json!({"csrf":csrf,"retention_days":30})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.json()["retained_from"], cut);
    assert_eq!(app.count("SELECT count(*) FROM events e JOIN devices d ON d.id=e.device_id WHERE d.user_id=$1 AND e.kind='focus'", uid).await, 0);
    let db = app.st.pool.get().await.unwrap();
    let seed = db
        .query_one("SELECT f.checkpoint_ts,f.class,f.project FROM retention_focus f JOIN devices d ON d.id=f.device_id WHERE d.user_id=$1", &[&uid])
        .await
        .unwrap();
    assert_eq!(seed.get::<_, f64>(0), cut - 2.0 * 86400.0);
    assert_eq!(seed.get::<_, String>(1), "editor");
    assert_eq!(seed.get::<_, String>(2), project);
    drop(db);
    credit::rebuild_user(&app.st.pool, uid).await.unwrap();
    assert!((retained_total(&app, uid, cut).await - expected).abs() < 0.001);
    let db = app.st.pool.get().await.unwrap();
    let report = accounting::load(&db, uid, cut, cut + 600.0, Some(&project), None).await.unwrap();
    assert!((report.buckets.counted_s() - expected).abs() < 0.001);
    let old: i64 = db.query_one("SELECT count(*) FROM user_tool_days WHERE user_id=$1 AND day<to_timestamp($2)::date", &[&uid, &cut]).await.unwrap().get(0);
    assert_eq!(old, 0, "private replay-context prompts never recreate expired rollups");
    drop(db);
    // A late upload older than raw retention cannot replace the saved boundary state.
    chain.push(cut - 3.0 * 86400.0, None, Kind::Focus { class: Class::Other });
    let r = upload(&app, &token, chain.take()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    credit::rebuild_user(&app.st.pool, uid).await.unwrap();
    assert!((retained_total(&app, uid, cut).await - expected).abs() < 0.001);
    let export = owner.get("/settings/export").await.json();
    assert_eq!(export["retention_focus"].as_array().unwrap().len(), 1);
    app.finish().await;
}

#[tokio::test]
async fn public_timestamp_filters_are_whole_days_and_cannot_reveal_class_details() {
    let app = TestApp::new().await;
    let mut owner = app.browser();
    owner.sign_in("Ada", "ada@example.com").await;
    let token = owner.pair("laptop").await;
    let project = project_id("ada/work");
    let day = (now() / 86400.0).floor() * 86400.0 - 86400.0;
    let mut chain = Chain::default();
    chain.editing(&project, day + 3600.0, day + 4200.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    app.exec("UPDATE projects SET hidden=false").await;
    let date = chrono::DateTime::from_timestamp(day as i64, 0).unwrap().format("%Y-%m-%d").to_string();
    let a = format!("/api/v1/users/ada/stats?total_seconds=true&start_date={date}T01:00:00Z&end_date={date}T01:00:01Z");
    let b=format!("/api/v1/users/ada/stats?total_seconds=true&start_date={date}T12:00:00Z&end_date={date}T12:01:00Z&test_param=true&filter_by_category=ai%20coding&no_ai_coding=true");
    let first = app.api(Method::GET, &a, None, None).await;
    let second = app.api(Method::GET, &b, None, None).await;
    assert_eq!(first.status, StatusCode::OK);
    assert_eq!(first.json(), second.json());
    assert!(first.json()["total_seconds"].as_f64().unwrap() >= 599.0);
    let details = app.api(Method::GET, &format!("/api/v1/users/ada/stats?start_date={date}&features=languages,projects"), None, None).await.json();
    for field in ["languages", "parallax", "streak", "unique_total_seconds"] {
        assert!(details["data"].get(field).is_none(), "{field}");
    }
    app.finish().await;
}

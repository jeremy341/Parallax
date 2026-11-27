mod common;

use axum::http::StatusCode;
use common::{upload, Browser, Chain, TestApp};
use parallax_core::accounting::{self, Buckets};
use parallax_core::event::{Class, Event, Kind};
use parallax_server::{accounting as stored, util::now};

async fn user(app: &TestApp, b: &mut Browser<'_>) -> (i64, String) {
    b.sign_in("Ada Lovelace", "ada@example.com").await;
    let token = b.pair("laptop").await;
    let id = app
        .st
        .pool
        .get()
        .await
        .unwrap()
        .query_one("SELECT id FROM users WHERE username='ada'", &[])
        .await
        .unwrap()
        .get(0);
    (id, token)
}

#[tokio::test]
async fn shared_projection_matches_replay_after_upload_and_rejects_duplicate_inflation() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let (id, token) = user(&app, &mut b).await;
    let device: i64 = app
        .st
        .pool
        .get()
        .await
        .unwrap()
        .query_one("SELECT id FROM devices WHERE user_id=$1", &[&id])
        .await
        .unwrap()
        .get(0);
    let start = (now() / 86400.).floor() * 86400. - 86400. + 36000.;
    let mut c = Chain::default();
    c.push(
        start,
        Some("project:v1:0000000000000000000000000000000000000000000000000000000000000012"),
        Kind::Focus {
            class: Class::Editor,
        },
    );
    c.push(
        start + 60.,
        None,
        Kind::Present {
            input: Some("fffffffffffffff".into()),
        },
    );
    c.push_from(
        start + 60.,
        Some("project:v1:0000000000000000000000000000000000000000000000000000000000000012"),
        "claude-code",
        Kind::AgentStart {
            session: "s".into(),
        },
    );
    c.push(start + 120., None, Kind::Present { input: None });
    c.push_from(
        start + 180.,
        Some("project:v1:0000000000000000000000000000000000000000000000000000000000000012"),
        "claude-code",
        Kind::ReplyDone {
            session: "s".into(),
            reply_words: 0,
            tools: 0,
            files_changed: 0,
            model: None,
        },
    );
    let json = c.take();
    let events: Vec<Event> = json
        .iter()
        .cloned()
        .map(|v| serde_json::from_value(v).unwrap())
        .collect();
    assert_eq!(
        upload(&app, &token, json.clone()).await.status,
        StatusCode::OK
    );
    let db = app.st.pool.get().await.unwrap();
    let report = stored::load(&db, id, start, start + 300., None, None)
        .await
        .unwrap();
    let devices = vec![(device, events)];
    let replay = accounting::replay(&devices, (start, start + 300.), None, None);
    assert_eq!(report, replay);
    drop(db);
    assert_eq!(
        upload(&app, &token, json).await.status,
        StatusCode::CONFLICT
    );
    let db = app.st.pool.get().await.unwrap();
    assert_eq!(
        stored::load(&db, id, start, start + 300., None, None)
            .await
            .unwrap(),
        report
    );
    let from = common::project_id("ada/site");
    let canonical = common::project_id("ada/canonical");
    db.execute("INSERT INTO project_aliases(user_id,alias,canonical) VALUES($1,$2,$3)", &[&id, &from, &canonical]).await.unwrap();
    let aliases = std::collections::BTreeMap::from([(from, canonical.clone())]);
    let merged = stored::load(&db, id, start, start + 300., Some(&canonical), None).await.unwrap();
    assert!(merged.buckets.counted_s() > 0.0, "alias comparison must contain actual credited activity");
    assert_eq!(merged, accounting::replay_with_aliases(&devices, &aliases, (start, start + 300.), Some(&canonical), None));
    db.execute("DELETE FROM project_aliases WHERE user_id=$1", &[&id])
        .await
        .unwrap();
    assert_eq!(
        stored::load(&db, id, start, start + 300., None, None)
            .await
            .unwrap(),
        report
    );
    drop(db);
    app.finish().await;
}

#[tokio::test]
async fn partition_is_global_before_project_device_and_range_filters() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let (id, _) = user(&app, &mut b).await;
    b.pair("desktop").await;
    let db = app.st.pool.get().await.unwrap();
    let devices: Vec<i64> = db
        .query(
            "SELECT id FROM devices WHERE user_id=$1 ORDER BY id",
            &[&id],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    let t = now() - 1000.;
    for (device, project, start, end) in [
        (devices[0], "a", t, t + 100.),
        (devices[1], "b", t + 20., t + 120.),
    ] {
        db.execute("INSERT INTO spans (user_id,device_id,project,start_ts,end_ts,class,rule) VALUES($1,$2,$3,$4,$5,'editing','credit_v8')",&[&id,&device,&project,&start,&end]).await.unwrap();
    }
    db.execute("INSERT INTO agent_spans(user_id,device_id,project,start_ts,end_ts) VALUES($1,$2,'b',$3,$4)",&[&id,&devices[1],&(t+50.),&(t+150.)]).await.unwrap();
    let all = stored::load(&db, id, t, t + 200., None, None)
        .await
        .unwrap();
    assert_eq!(
        all.buckets,
        Buckets {
            human_only_s: 50.,
            human_agent_s: 70.,
            agent_only_s: 30.,
            unknown_s: 0.,
            observed_s: 150.
        }
    );
    let a = stored::load(&db, id, t, t + 200., Some("a"), None)
        .await
        .unwrap();
    let b = stored::load(&db, id, t, t + 200., Some("b"), None)
        .await
        .unwrap();
    assert_eq!(a.buckets.counted_s(), 100.);
    assert_eq!(b.buckets.counted_s(), 20.);
    assert_eq!(
        a.buckets.observed_s + b.buckets.observed_s,
        all.buckets.observed_s
    );
    assert_eq!(
        stored::load(&db, id, t, t + 200., None, Some(devices[1]))
            .await
            .unwrap()
            .buckets,
        b.buckets
    );
    assert_eq!(
        stored::load(&db, id, t + 70., t + 110., None, None)
            .await
            .unwrap()
            .buckets
            .counted_s(),
        40.
    );
    drop(db);
    app.finish().await;
}

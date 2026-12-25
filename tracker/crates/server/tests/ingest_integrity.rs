mod common;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use common::{upload, user_id, Browser, Chain, TestApp};
use parallax_core::event::{Ask, Kind, Via, GENESIS};
use parallax_server::{accounts, util};
use serde_json::{json, Value};

async fn wakatime(app: &TestApp, key: &str, path: &str, body: Value) -> common::Resp {
    let request = Request::builder()
        .method(Method::POST)
        .uri(path)
        .header(header::AUTHORIZATION, format!("Bearer {key}"))
        .header(
            header::USER_AGENT,
            "wakatime/v1.102.1 vscode-wakatime/24.6.2",
        )
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    app.send(request).await
}

async fn signed_in<'a>(app: &'a TestApp) -> (Browser<'a>, i64, String) {
    let mut browser = app.browser();
    browser.sign_in("Ada Lovelace", "ada@example.com").await;
    let uid = user_id(app, "ada").await;
    let key = accounts::new_editor_key(&app.st, uid).await.unwrap();
    (browser, uid, key)
}

#[tokio::test]
async fn wakatime_batches_are_bounded_and_single_endpoint_rejects_arrays() {
    let app = TestApp::new().await;
    let (_browser, uid, key) = signed_in(&app).await;
    let one = wakatime(
        &app,
        &key,
        "/api/hackatime/v1/users/current/heartbeats",
        json!([{"time": 1_773_000_000.0}]),
    )
    .await;
    assert_eq!(one.status, StatusCode::BAD_REQUEST);

    let too_many = json!((0..1001)
        .map(|_| json!({"time": 1_773_000_000.0}))
        .collect::<Vec<_>>());
    let capped = wakatime(
        &app,
        &key,
        "/api/hackatime/v1/users/current/heartbeats.bulk",
        too_many,
    )
    .await;
    assert_eq!(capped.status, StatusCode::PAYLOAD_TOO_LARGE);

    let t = util::now() - 60.0;
    let accepted = wakatime(
        &app,
        &key,
        "/api/hackatime/v1/users/current/heartbeats.bulk",
        json!([
            {"time": t, "entity": "a.rs", "project": "acme/app"},
            {"time": t + 1.0, "entity": "b.rs", "project": "acme/app"}
        ]),
    )
    .await;
    assert_eq!(accepted.status, StatusCode::ACCEPTED, "{}", accepted.body);
    assert_eq!(accepted.json()["responses"].as_array().unwrap().len(), 2);
    assert_eq!(
        app.count("SELECT count(*) FROM heartbeats WHERE user_id = $1", uid)
            .await,
        2
    );
    app.finish().await;
}

#[tokio::test]
async fn wakatime_rejects_bad_times_and_control_text_but_keeps_ai_session_behavior() {
    let app = TestApp::new().await;
    let (_browser, uid, key) = signed_in(&app).await;
    let now = util::now();
    let invalid = wakatime(
        &app,
        &key,
        "/api/hackatime/v1/users/current/heartbeats.bulk",
        json!([
            {"time": 0.0, "entity": "zero.rs"},
            {"time": -1.0, "entity": "negative.rs"},
            {"time": now + 301.0, "entity": "future.rs"}
        ]),
    )
    .await;
    assert_eq!(invalid.status, StatusCode::ACCEPTED);
    assert!(invalid.json()["responses"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r[1] == 400));

    let control = wakatime(
        &app,
        &key,
        "/api/hackatime/v1/users/current/heartbeats",
        json!({"time": now - 30.0, "entity": "bad\npath.rs", "project": "acme/app"}),
    )
    .await;
    assert_eq!(control.status, StatusCode::BAD_REQUEST);
    assert_eq!(control.json()["error"], "bad text");

    let agent = wakatime(
        &app,
        &key,
        "/api/hackatime/v1/users/current/heartbeats",
        json!({"time": now - 20.0, "entity": "Claude session", "ai_session": "session-1"}),
    )
    .await;
    assert_eq!(agent.status, StatusCode::CREATED);
    assert_eq!(
        app.count("SELECT count(*) FROM heartbeats WHERE user_id = $1", uid)
            .await,
        0
    );
    app.finish().await;
}

#[tokio::test]
async fn wakatime_and_device_heartbeat_paths_share_the_deduplication_key() {
    let app = TestApp::new().await;
    let (mut browser, uid, key) = signed_in(&app).await;
    let token = browser.pair("ada-laptop").await;
    let t = util::now() - 60.0;
    let mut chain = Chain::default();
    chain.push(
        t,
        Some("acme/app"),
        Kind::Heartbeat {
            at: t,
            editor: None,
            language: Some("Rust".into()),
            category: None,
            path: Some("src/main.rs".into()),
            write: false,
            ai_lines: None,
            human_lines: None,
        },
    );
    let response = upload(&app, &token, chain.take()).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);

    let duplicate = wakatime(
        &app,
        &key,
        "/api/hackatime/v1/users/current/heartbeats",
        json!({"time": t, "entity": "src/main.rs", "project": "acme/app", "language": "Rust"}),
    )
    .await;
    assert_eq!(duplicate.status, StatusCode::CREATED, "{}", duplicate.body);
    assert_eq!(
        app.count("SELECT count(*) FROM heartbeats WHERE user_id = $1", uid)
            .await,
        1
    );
    app.finish().await;
}

#[tokio::test]
async fn tracking_off_uploads_and_the_device_keeps_syncing() {
    let app = TestApp::new().await;
    let (mut browser, _, _) = signed_in(&app).await;
    let token = browser.pair("ada-laptop").await;
    let t = util::now() - 600.0;
    let mut chain = Chain::default();
    chain.push(t, None, Kind::Pause { until: parallax_core::credit::TRACKING_OFF_UNTIL });
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    chain.push(t + 60.0, None, Kind::Resume {});
    chain.editing("acme/app", t + 120.0, t + 240.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    app.finish().await;
}

#[tokio::test]
async fn event_ingest_rejects_invalid_client_times_and_reply_word_counts() {
    let app = TestApp::new().await;
    let (mut browser, uid, _) = signed_in(&app).await;
    let token = browser.pair("ada-laptop").await;
    let t = util::now() - 60.0;
    let invalid = [
        ("bad_pause_until", Kind::Pause { until: t }),
        ("bad_pause_until", Kind::Pause { until: t + parallax_core::credit::PAUSE_MAX_SECS + 60.0 }),
        (
            "bad_asked",
            Kind::Answered {
                session: "s".into(),
                asked: t,
                why: Ask::Question,
                shown_words: 1,
                answer_words: 1,
            },
        ),
        (
            "bad_count",
            Kind::ReplyDone {
                session: "s".into(),
                reply_words: 100_001,
                tools: 0,
                files_changed: 0,
                model: None,
            },
        ),
        (
            "bad_heartbeat_ts",
            Kind::Heartbeat {
                at: util::now() + 301.0,
                editor: None,
                language: None,
                category: None,
                path: None,
                write: false,
                ai_lines: None,
                human_lines: None,
            },
        ),
    ];
    for (error, kind) in invalid {
        let mut chain = Chain::default();
        chain.push(t, Some("acme/app"), kind);
        let response = upload(&app, &token, chain.take()).await;
        assert_eq!(
            response.status,
            StatusCode::BAD_REQUEST,
            "{}",
            response.body
        );
        assert_eq!(response.json()["error"], error, "{}", response.body);
    }
    assert_eq!(app.count("SELECT count(*) FROM events e JOIN devices d ON d.id = e.device_id WHERE d.user_id = $1", uid).await, 0);

    let mut valid = Chain::default();
    valid.push(
        t,
        None,
        Kind::Pause {
            until: t + parallax_core::credit::PAUSE_MAX_SECS,
        },
    );
    assert_eq!(
        upload(&app, &token, valid.take()).await.status,
        StatusCode::OK
    );
    app.finish().await;
}

#[tokio::test]
async fn event_ingest_caps_distinct_projects_and_checks_sequence_overflow() {
    let app = TestApp::new().await;
    let (mut browser, uid, _) = signed_in(&app).await;
    let token = browser.pair("ada-laptop").await;

    let mut many = Chain::default();
    let t = util::now() - 60.0;
    for i in 0..1001 {
        let project = format!("org/project-{i}");
        many.push(t, Some(&project), Kind::Idle {});
    }
    let capped = upload(&app, &token, many.take()).await;
    assert_eq!(capped.status, StatusCode::BAD_REQUEST);
    assert_eq!(capped.json()["error"], "too_many_projects");
    assert_eq!(capped.json()["index"], 1000);

    let c = app.st.pool.get().await.unwrap();
    c.execute(
        "UPDATE devices SET event_count = $1, head = $2 WHERE user_id = $3",
        &[&i64::MAX, &GENESIS, &uid],
    )
    .await
    .unwrap();
    let mut overflow = Chain::default();
    overflow.push(t, Some("acme/app"), Kind::Idle {});
    let rejected = upload(&app, &token, overflow.take()).await;
    assert_eq!(rejected.status, StatusCode::BAD_REQUEST);
    assert_eq!(rejected.json()["error"], "seq_overflow");
    assert_eq!(app.count("SELECT count(*) FROM events e JOIN devices d ON d.id = e.device_id WHERE d.user_id = $1", uid).await, 0);
    app.finish().await;
}

#[tokio::test]
async fn duplicate_commit_rows_in_one_upload_preserve_first_seen_update_rules() {
    let app = TestApp::new().await;
    let (mut browser, uid, _) = signed_in(&app).await;
    let token = browser.pair("ada-laptop").await;
    let t = util::now() - 60.0;
    let mut chain = Chain::default();
    chain.push(t, Some("org/one"), Kind::Idle {});
    chain.push(t + 1.0, Some("org/two"), Kind::Idle {});
    chain.push(
        t + 2.0,
        Some("acme/app"),
        Kind::Commit {
            sha: "abcdef1".into(),
            files: 1,
            added: 2,
            removed: 0,
            authored: None,
            committed: None,
            via: Some(Via::Arrived),
            changes: Vec::new(),
            replaces: None,
            not_before: None,
        },
    );
    chain.push(
        t + 3.0,
        Some("acme/app"),
        Kind::Commit {
            sha: "abcdef1".into(),
            files: 3,
            added: 4,
            removed: 1,
            authored: None,
            committed: None,
            via: Some(Via::Commit),
            changes: Vec::new(),
            replaces: None,
            not_before: None,
        },
    );
    let response = upload(&app, &token, chain.take()).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);

    assert_eq!(
        app.count("SELECT count(*) FROM projects WHERE user_id = $1", uid)
            .await,
        3
    );
    let c = app.st.pool.get().await.unwrap();
    let row = c
        .query_one(
            "SELECT via, files, added, removed FROM commits WHERE user_id = $1",
            &[&uid],
        )
        .await
        .unwrap();
    assert_eq!(
        (
            row.get::<_, String>(0).as_str(),
            row.get::<_, i32>(1),
            row.get::<_, i32>(2),
            row.get::<_, i32>(3)
        ),
        ("commit", 3, 4, 1)
    );
    app.finish().await;
}

mod common;

use axum::http::{Method, StatusCode};
use common::review::person;
use common::TestApp;
use serde_json::json;

#[tokio::test]
async fn time_is_cut_by_commit_and_by_branch_and_never_exceeds_the_counted_time() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let mut eve = person(&app, "Eve").await;
    let id = ada.id;
    let device: i64 = app.count("SELECT id FROM devices WHERE user_id = $1", id).await;
    let start = "2025-03-02T10:00:00Z".parse::<chrono::DateTime<chrono::Utc>>().unwrap().timestamp();
    app.exec(&format!(
        "INSERT INTO projects (user_id, id, hidden, first_seen, last_seen) VALUES ({id}, 'ada/game', TRUE, {start}, {start});
         INSERT INTO projects (user_id, id, first_seen, last_seen) VALUES ({id}, 'ada/other', {start}, {start})"
    ))
    .await;
    for (a, b, project) in [(0, 1200, "ada/game"), (1200, 1500, "ada/other"), (1500, 3000, "ada/game")] {
        app.exec(&format!(
            "INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule)
             VALUES ({device}, {id}, {}, {}, '{project}', 'editing', 'parallax_1')",
            start + a,
            start + b
        ))
        .await;
    }
    // Two of the person's commits, and one that came with a pull.
    for (sha, at, via) in [("aaaaaaa", 600, "NULL"), ("bbbbbbb", 2100, "NULL"), ("ccccccc", 900, "'arrived'")] {
        app.exec(&format!(
            "INSERT INTO commits (user_id, project, sha, ts, files, added, removed, device_id, via)
             VALUES ({id}, 'ada/game', '{sha}', {}, 1, 2, 3, {device}, {via})",
            start + at
        ))
        .await;
    }
    // Reports a minute apart: `main` for ten minutes, then one without a branch, then `jump` for five.
    for (from, to, branch) in [(0, 540, "'main'"), (600, 600, "NULL"), (1500, 1740, "'jump'")] {
        app.exec(&format!(
            "INSERT INTO heartbeats (user_id, time, entity_hash, project, branch)
             SELECT {id}, s, 'h' || s, 'ada/game', {branch} FROM generate_series({}, {}, 60) s",
            start + from,
            start + to
        ))
        .await;
    }

    let r = ada.read("/api/app/project/commits?name=ada%2Fgame").await;
    let commits: Vec<_> = r["commits"].as_array().unwrap().iter().map(|c| (c["sha"].as_str().unwrap(), c["counted_s"].as_f64().unwrap())).collect();
    // 600 to 2100: 600 s before the other project, 600 s after it.
    assert_eq!(commits, [("bbbbbbb", 1200.0), ("aaaaaaa", 600.0)]);
    assert_eq!((r["since_last_commit_s"].as_f64(), r["more"].as_bool()), (Some(900.0), Some(false)));

    let r = ada.read("/api/app/project/branches?name=ada%2Fgame&from=2025-03-01&to=2025-03-31").await;
    assert_eq!(r["branches"], json!([{ "branch": "main", "counted_s": 600.0 }, { "branch": "jump", "counted_s": 360.0 }]));
    assert_eq!((r["counted_s"].as_f64(), r["no_branch_s"].as_f64()), (Some(2700.0), Some(1740.0)));

    for path in ["/api/app/project/commits?name=ada%2Fgame", "/api/app/project/branches?name=ada%2Fgame"] {
        assert_eq!(eve.get(path).await.status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(app.api(Method::GET, path, None, Some(&ada.token)).await.status, StatusCode::UNAUTHORIZED, "{path}");
    }
    app.finish().await;
}

mod common;

use axum::http::{header, StatusCode};
use common::{upload, user_id, Browser, Chain, Resp, TestApp};
use parallax_server::{accounts, programs, util::now};
use serde_json::Value;

async fn person<'a>(app: &'a TestApp, name: &str, role: &str) -> Browser<'a> {
    let mut b = app.browser();
    let username = name.to_lowercase();
    b.sign_in(name, &format!("{username}@example.com")).await;
    if role != "user" {
        accounts::grant(&app.st.pool, None, &username, role, "test").await.unwrap();
    }
    b
}

/// Creates an editor key from the settings page, as the person would, and returns the full key.
async fn editor_key(b: &mut Browser<'_>) -> String {
    let csrf = b.csrf().await;
    let page = b.post("/settings/key", &[("csrf", &csrf)]).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    let at = page.body.find("api_key = ").expect("key shown once") + "api_key = ".len();
    page.body[at..].split('<').next().unwrap().trim().to_string()
}

async fn activity(b: &mut Browser<'_>, query: &str) -> Resp {
    b.get(&format!("/api/app/activity{query}")).await
}

fn items(r: &Resp) -> Vec<Value> {
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    r.json()["items"].as_array().unwrap().clone()
}

fn actions(items: &[Value]) -> Vec<String> {
    items.iter().map(|i| i["action"].as_str().unwrap().to_string()).collect()
}

fn assert_hidden(body: &str, secrets: &[&str]) {
    for secret in secrets {
        assert!(!body.contains(secret), "activity leaks {secret:?}: {body}");
    }
}

#[tokio::test]
async fn a_user_sees_their_own_allowed_rows_newest_first_and_nothing_else() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada", "user").await;
    let mut bea = person(&app, "Bea", "user").await;
    let mut staff = person(&app, "Staffer", "admin").await;
    let staff_id = user_id(&app, "staffer").await;
    let ada_id = user_id(&app, "ada").await;

    // Ada's own actions: an editor key, a replacement, and a project merge and split.
    let ada_key = editor_key(&mut ada).await;
    let ada_key_2 = editor_key(&mut ada).await;
    assert_ne!(ada_key, ada_key_2);
    let token = ada.pair("ada-laptop").await;
    let t = now();
    let mut chain = Chain::default();
    chain.editing("ai-tracking", t - 9000.0, t - 8400.0);
    chain.editing("example/parallax", t - 7200.0, t - 6600.0);
    assert_eq!(upload(&app, &token, chain.take()).await.status, StatusCode::OK);
    let csrf = ada.get("/settings").await.csrf();
    let merged = ada.post("/settings/projects/merge", &[("csrf", &csrf), ("from", "ai-tracking"), ("into", "example/parallax")]).await;
    assert_eq!(merged.status, StatusCode::OK, "{}", merged.body);
    let split = ada.post("/settings/projects/unmerge", &[("csrf", &csrf), ("alias", "ai-tracking")]).await;
    assert_eq!(split.status, StatusCode::OK, "{}", split.body);

    // A device-limit retirement. The real path needs 26 computers, so the row is seeded with a field that must never show.
    app.exec(&format!(
        "INSERT INTO audit_log (actor_id, action, target_user_id, detail) VALUES (NULL, 'device.retire', {ada_id}, '{{\"count\":1,\"limit\":25,\"ip\":\"203.0.113.9\"}}')"
    ))
    .await;

    // Staff act on Ada's account. None of this may show her who did it, what they wrote, or why.
    accounts::grant(&app.st.pool, Some(staff_id), "ada", "reviewer", "admin").await.unwrap();
    let review = staff.get("/staff/review/@ada").await;
    assert_eq!(review.status, StatusCode::OK, "{}", review.body);
    let staff_csrf = review.csrf();
    let note = staff.post("/staff/review/@ada/notes", &[("csrf", &staff_csrf), ("body", "SECRET-NOTE-BODY")]).await;
    assert_eq!(note.status, StatusCode::SEE_OTHER, "{}", note.body);
    let trust = staff.post("/staff/review/@ada/trust", &[("csrf", &staff_csrf), ("trust", "suspicious"), ("reason", "SECRET-REASON")]).await;
    assert_eq!(trust.status, StatusCode::SEE_OTHER, "{}", trust.body);
    assert_eq!(app.count("SELECT count(*) FROM audit_log WHERE target_user_id = $1 AND action = 'trust.set' AND detail->>'reason' = 'SECRET-REASON'", ada_id).await, 1);

    // A program reads Ada's public stats with its key.
    programs::create(&app.st.pool, None, "stardance", "Stardance", "test").await.unwrap();
    let program_key = programs::new_key(&app.st.pool, None, "stardance", Some("site"), "test").await.unwrap().0;
    let read = app.api(axum::http::Method::GET, "/api/v1/users/ada/stats", None, Some(&program_key)).await;
    assert_eq!(read.status, StatusCode::OK, "{}", read.body);

    let feed = activity(&mut ada, "").await;
    let shown = items(&feed);
    assert_eq!(
        actions(&shown),
        ["program.read", "review.view", "role.change", "device.retire", "project.unmerge", "project.merge", "editor_key.rotate", "editor_key.create"],
        "{}",
        feed.body
    );
    let by = |action: &str| shown.iter().find(|i| i["action"] == action).unwrap().clone();
    assert_eq!(by("program.read")["summary"], "Stardance read your stats");
    assert_eq!(by("role.change")["summary"], "Role changed from user to reviewer");
    assert_eq!(by("role.change")["detail"], serde_json::json!({ "from": "user", "to": "reviewer" }));
    assert_eq!(by("device.retire")["detail"], serde_json::json!({ "count": 1, "limit": 25 }));
    assert_eq!(by("project.merge")["summary"], "Project ai-tracking merged into example/parallax");
    assert_eq!(by("project.unmerge")["summary"], "Project ai-tracking split from example/parallax");
    assert_eq!(by("review.view")["detail"], serde_json::json!({}));
    assert!(shown.iter().all(|i| i["at"].as_f64().unwrap() > 1_700_000_000.0));

    let body = &feed.body;
    assert_hidden(
        body,
        &[
            "staffer", "Staffer", "SECRET", "suspicious", "203.0.113", "\"ip\"", "\"via\"", "\"reason\"", "\"prefix\"", "\"note_id\"",
            "\"key_id\"", "\"actor_id\"", "\"target_user_id\"", "\"user_id\"", "kp_", "review.note", "trust", "bea", "Bea",
            &ada_key, &ada_key_2, &ada_key[..8], &ada_key_2[..8], &program_key[..11], &program_key,
        ],
    );
    // Every item has exactly these keys: no actor, target or via fields ride along.
    for item in &shown {
        let mut keys: Vec<&str> = item.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["action", "at", "detail", "id", "summary"], "{item}");
    }

    // Bea sees only her own key creation, and none of Ada's rows.
    let bea_key = editor_key(&mut bea).await;
    let bea_feed = activity(&mut bea, "").await;
    assert_eq!(actions(&items(&bea_feed)), ["editor_key.create"], "{}", bea_feed.body);
    assert_hidden(&bea_feed.body, &["Ada", "ada", "Stardance", "stardance", "ai-tracking", &ada_key[..8], &ada_key, &bea_key]);

    // Ada's feed after Bea's key exists still has none of Bea's rows.
    let ada_again = activity(&mut ada, "").await;
    assert_eq!(items(&ada_again).len(), 8, "{}", ada_again.body);
    assert_hidden(&ada_again.body, &[&bea_key[..8], &bea_key, "Bea"]);
    app.finish().await;
}

#[tokio::test]
async fn other_audit_rows_and_hidden_fields_never_reach_the_feed() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada", "user").await;
    let _staff = person(&app, "Watcher", "admin").await;
    let ada_id = user_id(&app, "ada").await;
    let watcher_id = user_id(&app, "watcher").await;

    // Rows with actions outside the allowlist, targeting Ada, carrying text that must stay private.
    app.exec(&format!(
        "INSERT INTO audit_log (actor_id, action, target_user_id, detail) VALUES
           ({watcher_id}, 'review.note', {ada_id}, '{{\"note_id\":7,\"chars\":12}}'),
           ({watcher_id}, 'trust.set', {ada_id}, '{{\"from\":\"trusted\",\"to\":\"suspicious\",\"reason\":\"SECRET-REASON\"}}'),
           ({watcher_id}, 'secret.future', {ada_id}, '{{\"ip\":\"198.51.100.7\"}}'),
           (NULL, 'account.delete', {ada_id}, '{{\"user_id\":{ada_id}}}'),
           ({watcher_id}, 'admin.view', NULL, '{{\"q\":\"SECRET-ADMIN\"}}'),
           (NULL, 'program.read', {ada_id}, '{{\"endpoint\":\"stats\"}}')"
    ))
    .await;

    let feed = activity(&mut ada, "").await;
    let shown = items(&feed);
    assert!(shown.is_empty(), "nothing allowed was recorded: {}", feed.body);
    assert_eq!(feed.json()["next_before"], Value::Null);
    assert_hidden(&feed.body, &["SECRET", "198.51.100", "watcher", "Watcher", "review.", "trust", "secret.future", "account.delete", "admin.view", "stats"]);

    // An allowed row whose detail carries hidden fields shows only what its summary needs.
    app.exec(&format!(
        "INSERT INTO audit_log (actor_id, action, target_user_id, detail) VALUES
           ({ada_id}, 'editor_key.create', {ada_id}, '{{\"prefix\":\"abcd1234\",\"via\":\"settings\",\"actor_username\":\"watcher\"}}'),
           ({ada_id}, 'project.merge', {ada_id}, '{{\"from\":\"a/one\",\"into\":\"a/two\",\"ip\":\"198.51.100.8\"}}')"
    ))
    .await;
    let feed = activity(&mut ada, "").await;
    assert_eq!(actions(&items(&feed)), ["project.merge", "editor_key.create"], "{}", feed.body);
    assert_eq!(items(&feed)[0]["detail"], serde_json::json!({ "from": "a/one", "into": "a/two" }));
    assert_eq!(items(&feed)[1]["detail"], serde_json::json!({}));
    assert_hidden(&feed.body, &["abcd1234", "198.51.100", "watcher", "settings", "\"via\"", "\"prefix\""]);

    // A row missing a field its summary needs is dropped rather than shown half-formed.
    app.exec(&format!("INSERT INTO audit_log (actor_id, action, target_user_id, detail) VALUES ({ada_id}, 'program.read', {ada_id}, '{{\"endpoint\":\"stats\"}}')")).await;
    assert_eq!(actions(&items(&activity(&mut ada, "").await)), ["project.merge", "editor_key.create"]);
    app.finish().await;
}

#[tokio::test]
async fn pages_are_newest_first_bounded_and_keyset_paginated() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada", "user").await;
    let ada_id = user_id(&app, "ada").await;
    let bea_id = {
        let _bea = person(&app, "Bea", "user").await;
        user_id(&app, "bea").await
    };
    app.exec(&format!(
        "INSERT INTO audit_log (actor_id, action, target_user_id, detail)
         SELECT {ada_id}, 'device.retire', {ada_id}, jsonb_build_object('count', n, 'limit', 25)
         FROM generate_series(1, 55) AS n"
    ))
    .await;
    app.exec(&format!("INSERT INTO audit_log (actor_id, action, target_user_id, detail) VALUES ({bea_id}, 'device.retire', {bea_id}, '{{\"count\":777,\"limit\":25}}')")).await;

    let first = activity(&mut ada, "").await;
    let page1 = items(&first);
    assert_eq!(page1.len(), 20, "the default page is 20");
    let ids1: Vec<i64> = page1.iter().map(|i| i["id"].as_i64().unwrap()).collect();
    assert!(ids1.windows(2).all(|w| w[0] > w[1]), "newest first: {ids1:?}");
    let cursor1 = first.json()["next_before"].as_i64().expect("more pages");
    assert_eq!(cursor1, *ids1.last().unwrap());
    assert_eq!(page1[0]["summary"], "55 computers signed out to stay within the limit of 25");
    assert_eq!(page1[19]["summary"], "36 computers signed out to stay within the limit of 25");

    let second = activity(&mut ada, &format!("?limit=20&before={cursor1}")).await;
    let page2 = items(&second);
    assert_eq!(page2.len(), 20);
    let cursor2 = second.json()["next_before"].as_i64().expect("more pages");
    assert!(page2.iter().all(|i| i["id"].as_i64().unwrap() < cursor1));

    let third = activity(&mut ada, &format!("?limit=20&before={cursor2}")).await;
    let page3 = items(&third);
    assert_eq!(page3.len(), 15, "the last page holds the rest");
    assert_eq!(third.json()["next_before"], Value::Null);
    let ids2: Vec<i64> = page2.iter().map(|i| i["id"].as_i64().unwrap()).collect();
    let ids3: Vec<i64> = page3.iter().map(|i| i["id"].as_i64().unwrap()).collect();
    let mut all = [ids1, ids2, ids3].concat();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), 55, "every one of Ada's rows once across the pages");

    let every: String = [&page1, &page2, &page3].iter().map(|p| serde_json::to_string(p).unwrap()).collect();
    assert!(!every.contains("777 computers"), "Bea's row never appears on Ada's pages");

    let big = activity(&mut ada, "?limit=500").await;
    assert_eq!(items(&big).len(), 50, "a page is capped at 50");
    assert_eq!(items(&activity(&mut ada, "?limit=0").await).len(), 1, "a page is at least 1");
    assert_eq!(items(&activity(&mut ada, "?limit=").await).len(), 20, "an empty limit is the default");
    for bad in ["?limit=many", "?before=soon", "?before=1.5"] {
        let r = activity(&mut ada, bad).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}: {}", r.body);
        assert!(r.json()["error"].is_string(), "{bad}: {}", r.body);
    }
    app.finish().await;
}

#[tokio::test]
async fn signed_out_requests_are_refused_as_json() {
    let app = TestApp::new().await;
    let mut anonymous = app.browser();
    let r = anonymous.get("/api/app/activity").await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.body);
    let ct = r.headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("");
    assert!(ct.starts_with("application/json"), "{ct:?}");
    assert_eq!(r.headers[header::CACHE_CONTROL].to_str().unwrap(), "no-store");
    assert!(!r.body.contains("<html"), "{}", r.body);
    app.finish().await;
}

#[tokio::test]
async fn staff_reviews_show_once_a_day_with_the_date_only() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada", "user").await;
    let _staff = person(&app, "Watcher", "admin").await;
    let ada_id = user_id(&app, "ada").await;
    let watcher_id = user_id(&app, "watcher").await;

    // Two views on one day, one on another, and one of Ada's own, which is not a staff review.
    app.exec(&format!(
        "INSERT INTO audit_log (actor_id, action, target_user_id, detail, at) VALUES
           ({watcher_id}, 'review.view', {ada_id}, '{{\"page\":\"user\",\"q\":\"SECRET-QUERY\"}}', '2026-03-01 09:15:00+00'),
           ({watcher_id}, 'review.view', {ada_id}, '{{\"page\":\"github\"}}', '2026-03-01 17:40:00+00'),
           ({watcher_id}, 'review.view', {ada_id}, '{{}}', '2026-03-04 12:00:00+00'),
           ({ada_id}, 'review.view', {ada_id}, '{{}}', '2026-03-05 12:00:00+00')"
    ))
    .await;
    app.exec(&format!("UPDATE users SET timezone = 'UTC' WHERE id = {ada_id}")).await;

    let feed = activity(&mut ada, "").await;
    let shown = items(&feed);
    assert_eq!(actions(&shown), ["review.view", "review.view"], "{}", feed.body);
    for item in &shown {
        assert_eq!(item["at"].as_f64().unwrap() % 86400.0, 0.0, "the start of the day, not the moment: {}", feed.body);
        assert_eq!(item["detail"], serde_json::json!({}));
    }
    assert_hidden(&feed.body, &["SECRET", "Watcher", "watcher", "github"]);
    app.finish().await;
}

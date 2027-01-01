//! The JSON reads under /api/v1 as a program written for Hackatime sees them: paths, status codes, error bodies and
//! field names.

mod common;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use common::review::{connect, disconnect, person, program, site_role, Person, Program, ALL};
use common::{Resp, TestApp};
use parallax_server::{accounts, limits::Bucket};
use serde_json::{json, Value};

const D: f64 = 1_780_272_000.0;
const DAYS: &str = "start_date=2026-06-01&end_date=2026-06-02";

async fn get(app: &TestApp, path: &str, key: Option<&str>) -> Resp {
    app.api(Method::GET, path, None, key).await
}

async fn reply(app: &TestApp, path: &str, key: Option<&str>) -> (StatusCode, Value) {
    let r = get(app, path, key).await;
    (r.status, r.json())
}

async fn span(app: &TestApp, p: &Person<'_>, start: f64, secs: f64, project: &str, class: &str) {
    app.exec(&format!(
        "INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule)
         SELECT id, user_id, {}, {}, '{project}', '{class}', 'parallax_1' FROM devices WHERE user_id = {}",
        D + start,
        D + start + secs,
        p.id
    ))
    .await;
}

async fn beat(app: &TestApp, p: &Person<'_>, time: f64, project: &str) {
    app.exec(&format!(
        "INSERT INTO heartbeats (user_id, time, entity_hash, project, language, editor) VALUES ({}, {time}, 'h{time}', '{project}', 'Rust', 'VSCode')",
        p.id
    ))
    .await;
}

async fn hide(app: &TestApp, p: &Person<'_>, project: &str) {
    app.exec(&format!(
        "INSERT INTO projects (user_id, id, hidden, first_seen, last_seen) VALUES ({}, '{project}', true, 0, 0)",
        p.id
    ))
    .await;
}

/// A token the app got for this person with these scopes.
async fn token(app: &TestApp, program: &Program, p: &Person<'_>, scopes: &str) -> String {
    let token = format!("app_{}-{}", program.slug, p.id);
    connect(app, program, p, scopes).await;
    let hash = parallax_server::util::hash(&token);
    app.exec(&format!(
        "UPDATE app_grants SET token_hash = '{hash}' WHERE user_id = {} AND program_id = (SELECT id FROM programs WHERE slug = '{}')",
        p.id, program.slug
    ))
    .await;
    token
}

/// Ada has 10 minutes of AI work and 5 of editing on `open`, 5 on `other`, and 20 on a hidden project.
async fn worked<'a>(app: &'a TestApp) -> (Person<'a>, Program, String) {
    let ada = person(app, "Ada").await;
    let games = program(app, "games").await;
    let token = token(app, &games, &ada, ALL).await;
    span(app, &ada, 0.0, 600.0, "open", "typing").await;
    span(app, &ada, 1000.0, 300.0, "open", "editing").await;
    span(app, &ada, 2000.0, 300.0, "other", "editing").await;
    span(app, &ada, 3000.0, 1200.0, "secret", "editing").await;
    hide(app, &ada, "secret").await;
    beat(app, &ada, D + 100.0, "open").await;
    beat(app, &ada, D + 3100.0, "secret").await;
    (ada, games, token)
}

#[tokio::test]
async fn project_time_has_hackatimes_shape_and_errors() {
    let app = TestApp::new().await;
    let (ada, games, token) = worked(&app).await;
    let t = Some(token.as_str());
    let path = |q: &str| format!("/api/v1/authenticated/project_time?{q}");

    let (status, v) = reply(&app, &path(&format!("projects=open,%20other,secret,nope,open&{DAYS}")), t).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    let row = |name: &str, secs: i64, ai: i64| json!({ "name": name, "total_seconds": secs, "ai_seconds": ai, "lapse_seconds": 0, "lapse_clips": [] });
    assert_eq!(
        v,
        json!({
            "user_id": ada.id, "banned": false, "start_time": "2026-06-01T00:00:00Z", "end_time": "2026-06-03T00:00:00Z",
            "total_seconds": 1200, "ai_seconds": 600, "lapse_seconds": 0,
            "projects": [row("open", 900, 600), row("other", 300, 0), row("secret", 0, 0), row("nope", 0, 0)],
        }),
        "a hidden project answers like a missing one"
    );
    // Epoch seconds, the end excluded, and `projects[]`.
    let (_, v) = reply(&app, &path(&format!("projects[]=open&projects[]=other&start_date={}&end_date={}", D as i64, D as i64 + 300)), t).await;
    assert_eq!(v["total_seconds"], 300, "{v}");

    let many: Vec<String> = (0..51).map(|i| format!("p{i}")).collect();
    for (query, message) in [
        ("start_date=2026-06-01&end_date=2026-06-02".to_string(), "projects is required"),
        (format!("projects=,&{DAYS}"), "projects is required"),
        (format!("projects={}&{DAYS}", many.join(",")), "at most 50 projects per request"),
        ("projects=a&end_date=2026-06-02".into(), "start_date is required"),
        ("projects=a&start_date=2026-06-01".into(), "end_date is required"),
        ("projects=a&start_date=yesterday&end_date=2026-06-02".into(), "invalid start_date: use YYYY-MM-DD or epoch seconds"),
        ("projects=a&start_date=2026-06-01&end_date=2026-13-01".into(), "invalid end_date: use YYYY-MM-DD or epoch seconds"),
        ("projects=a&start_date=2026-06-02&end_date=2026-06-01".into(), "end_date must be after start_date"),
        ("projects=a&start_date=2026-01-01&end_date=2027-01-02".into(), "the range may span at most 366 days"),
    ] {
        assert_eq!(reply(&app, &path(&query), t).await, (StatusCode::BAD_REQUEST, json!({ "error": message })), "{query}");
    }
    assert_eq!(get(&app, &path("projects=a&start_date=2026-01-01&end_date=2027-01-01"), t).await.status, StatusCode::OK, "366 days");
    assert_eq!(get(&app, &path("projects=a"), Some(&games.key)).await.status, StatusCode::UNAUTHORIZED, "a program key is not the person's token");
    app.finish().await;
}

#[tokio::test]
async fn heartbeats_are_for_the_person_and_their_app_and_never_name_hidden_projects() {
    let app = TestApp::new().await;
    let (ada, games, token) = worked(&app).await;
    let (t, key) = (Some(token.as_str()), accounts::new_editor_key(&app.st, ada.id).await.unwrap());
    let latest = "/api/v1/authenticated/heartbeats/latest";

    // No editor reported the last counted time, so its end stands in.
    let (status, v) = reply(&app, latest, t).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!((&v["time"], &v["project"], &v["category"], &v["editor"]), (&json!(D + 2300.0), &json!("other"), &json!("coding"), &Value::Null), "{v}");
    beat(&app, &ada, D + 2400.0, "open").await;
    let (_, v) = reply(&app, latest, t).await;
    assert_eq!(
        v,
        json!({
            "id": ((D + 2400.0) * 1e6) as i64, "created_at": null, "time": D + 2400.0, "category": "coding", "project": "open",
            "language": "Rust", "editor": "VSCode", "operating_system": null, "machine": null, "entity": null,
        }),
        "the newest visible one"
    );
    app.exec(&format!("DELETE FROM heartbeats WHERE time = {}", D + 2400.0)).await;

    let (status, v) = reply(&app, "/api/v1/my/heartbeats/most_recent", Some(&key)).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!((v["has_heartbeat"].clone(), v["editor"].clone()), (json!(true), json!("VSCode")));
    assert_eq!(v["heartbeat"]["project"], "secret", "the person sees their own hidden projects");
    assert!(v["time_ago"].as_str().unwrap().ends_with(" ago"), "{v}");
    for field in ["id", "user_id", "time", "entity", "type", "category", "branch", "language", "machine", "source_type", "is_write"] {
        assert!(v["heartbeat"].get(field).is_some(), "{field}: {v}");
    }
    let (_, v) = reply(&app, "/api/v1/my/heartbeats/most_recent?editor=vscode", t).await;
    assert_eq!(v["heartbeat"]["project"], "open", "{v}");
    let (_, v) = reply(&app, "/api/v1/my/heartbeats/most_recent?editor=vim", t).await;
    assert_eq!(v, json!({ "has_heartbeat": false, "heartbeat": null, "editor": null, "time_ago": null }));

    // An app is not given the branch.
    app.exec("UPDATE heartbeats SET branch = 'quiet-idea'").await;
    for path in ["/api/v1/my/heartbeats/most_recent", "/api/v1/my/heartbeats?start_time=2026-06-01&end_time=2026-06-02"] {
        assert!(get(&app, path, Some(&key)).await.body.contains("quiet-idea"), "{path}");
        assert!(!get(&app, path, t).await.body.contains("quiet-idea"), "{path}");
    }

    let range = "/api/v1/my/heartbeats?start_time=2026-06-01&end_time=2026-06-02";
    let (status, v) = reply(&app, range, Some(&key)).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!(
        (v["start_time"].clone(), v["end_time"].clone(), v["total_seconds"].clone()),
        (json!("2026-06-01T00:00:00.000Z"), json!("2026-06-02T00:00:00.000Z"), json!(2400))
    );
    assert_eq!(v["heartbeats"].as_array().unwrap().len(), 2);
    let r = get(&app, range, t).await;
    assert!(!r.body.contains("secret"), "{}", r.body);
    assert_eq!((r.json()["total_seconds"].clone(), r.json()["heartbeats"].as_array().unwrap().len()), (json!(1200), 1));
    let (_, v) = reply(&app, "/api/v1/my/heartbeats", Some(&key)).await;
    assert!(v["start_time"].as_str().unwrap().ends_with("T00:00:00.000Z"), "today by default: {v}");

    // Basic works for the key, as Hackatime takes it. A key in the address doesn't, nor does a program's key.
    let basic = format!("Basic {}", base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &key));
    let r = app.send(Request::builder().uri(range).header(header::AUTHORIZATION, basic).body(Body::empty()).unwrap()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let unauthorized = (StatusCode::UNAUTHORIZED, json!({ "error": "Unauthorized" }));
    for (path, k) in [
        (range.to_string(), None),
        (format!("{range}&api_key={key}"), None),
        (range.to_string(), Some(games.key.as_str())),
        ("/api/v1/my/heartbeats/most_recent".to_string(), Some("nonsense")),
    ] {
        assert_eq!(reply(&app, &path, k).await, unauthorized, "{path} {k:?}");
    }
    for k in [None, Some(key.as_str()), Some(games.key.as_str())] {
        assert_eq!(get(&app, latest, k).await.status, StatusCode::UNAUTHORIZED, "{k:?}");
    }

    app.exec("DELETE FROM heartbeats").await;
    app.exec("DELETE FROM spans").await;
    assert_eq!(reply(&app, latest, t).await, (StatusCode::OK, json!({ "heartbeat": null })));

    disconnect(&app, &games, &ada).await;
    for path in [latest, range, "/api/v1/authenticated/project_time?projects=open&start_date=2026-06-01&end_date=2026-06-02"] {
        assert_eq!(get(&app, path, t).await.status, StatusCode::UNAUTHORIZED, "revoked: {path}");
    }
    app.finish().await;
}

#[tokio::test]
async fn a_banned_persons_app_token_reads_only_me() {
    let app = TestApp::new().await;
    let (ada, games, token) = worked(&app).await;
    let t = Some(token.as_str());
    app.exec("UPDATE users SET trust = 'banned', is_public = false").await;

    let (status, v) = reply(&app, "/api/v1/authenticated/me", t).await;
    assert_eq!((status, v["trust_factor"].clone()), (StatusCode::OK, json!({ "trust_level": "red", "trust_value": 1 })));
    let unauthorized = (StatusCode::UNAUTHORIZED, json!({ "error": "Unauthorized" }));
    for path in [
        "/api/v1/authenticated/hours".to_string(),
        "/api/v1/authenticated/projects".into(),
        "/api/v1/authenticated/streak".into(),
        "/api/v1/authenticated/heartbeats/latest".into(),
        format!("/api/v1/authenticated/project_time?projects=open&{DAYS}"),
        "/api/v1/my/heartbeats".into(),
    ] {
        assert_eq!(reply(&app, &path, t).await, unauthorized, "{path}");
    }
    assert_eq!(get(&app, &format!("/api/v1/users/{}/stats", ada.id), t).await.status, StatusCode::FORBIDDEN, "private, as to anyone");
    assert_eq!(get(&app, "/api/v1/users/my/stats", t).await.status, StatusCode::NOT_FOUND);
    assert_eq!(get(&app, "/api/v1/users/ada/projects", Some(&games.key)).await.status, StatusCode::FORBIDDEN);
    app.finish().await;
}

#[tokio::test]
async fn suspicion_is_told_only_to_verified_programs_that_hold_a_secret() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    let games = program(&app, "games").await;
    let token = token(&app, &games, &ada, ALL).await;
    app.exec("UPDATE users SET trust = 'suspicious'").await;
    let trust = || async { reply(&app, "/api/v1/authenticated/me", Some(&token)).await.1["trust_factor"].clone() };
    assert_eq!(trust().await, json!({ "trust_level": "blue", "trust_value": 0 }), "verified, but no secret");
    app.exec("UPDATE programs SET client_secret_hash = 'x'").await;
    assert_eq!(trust().await, json!({ "trust_level": "yellow", "trust_value": 3 }));
    app.exec("UPDATE programs SET verified = false").await;
    assert_eq!(trust().await, json!({ "trust_level": "blue", "trust_value": 0 }));
    assert_eq!(get(&app, "/api/v1/users/ada/trust_factor", None).await.json()["trust_level"], "blue");
    app.finish().await;
}

#[tokio::test]
async fn apps_read_others_as_the_public_does_and_projects_leave_out_archived_ones() {
    let app = TestApp::new().await;
    let (ada, games, token) = worked(&app).await;
    let bea = person(&app, "Bea").await;
    span(&app, &bea, 3600.0, 600.0, "bea-app", "editing").await;
    let t = Some(token.as_str());

    // Someone else's public stats: whole days, and no times.
    let (status, v) = reply(&app, "/api/v1/users/bea/stats?total_seconds=true&start_date=2026-06-01T01:05:00Z", t).await;
    assert_eq!((status, v), (StatusCode::OK, json!({ "total_seconds": 600 })));
    assert_eq!(get(&app, "/api/v1/users/bea/heartbeats/spans", t).await.status, StatusCode::FORBIDDEN);
    assert_eq!(get(&app, "/api/v1/leaderboard", t).await.status, StatusCode::OK);
    app.exec(&format!("UPDATE users SET is_public = false WHERE id = {}", bea.id)).await;
    assert_eq!(
        reply(&app, "/api/v1/users/bea/stats", t).await,
        (StatusCode::FORBIDDEN, json!({ "error": "user has disabled public stats" }))
    );
    // An app without `read` is the public even for its own person.
    let other = program(&app, "other").await;
    let only_profile = self::token(&app, &other, &bea, "{profile}").await;
    assert_eq!(get(&app, "/api/v1/users/bea/stats", Some(&only_profile)).await.status, StatusCode::FORBIDDEN);

    app.exec(&format!("INSERT INTO projects (user_id, id, archived, first_seen, last_seen) VALUES ({}, 'other', true, 0, 0)", ada.id)).await;
    let window = "start=2026-06-01&end=2026-06-03";
    for k in [t, Some(games.key.as_str())] {
        let r = get(&app, &format!("/api/v1/users/ada/projects/details?{window}"), k).await;
        assert_eq!(r.json()["projects"].as_array().unwrap().len(), 1, "{}", r.body);
        assert!(!r.body.contains("secret"), "{}", r.body);
        assert_eq!(
            reply(&app, &format!("/api/v1/users/ada/project/other?{window}"), k).await,
            (StatusCode::NOT_FOUND, json!({ "error": "found nuthin" }))
        );
    }
    let names = |v: Value| v["projects"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(names(reply(&app, "/api/v1/authenticated/projects", t).await.1), ["open"], "all time by default");
    assert_eq!(names(reply(&app, "/api/v1/authenticated/projects?include_archived=true", t).await.1), ["open", "other"]);
    app.finish().await;
}

#[tokio::test]
async fn site_totals_are_for_signed_in_staff_only() {
    let app = TestApp::new().await;
    let mut ada = person(&app, "Ada").await;
    let games = program(&app, "games").await;
    let token = token(&app, &games, &ada, ALL).await;
    let key = accounts::new_editor_key(&app.st, ada.id).await.unwrap();
    app.exec(&format!(
        "INSERT INTO user_days (user_id, day, project, class, seconds) VALUES ({0}, '2026-06-01', 'p', 'editing', 100), ({0}, '2026-06-01', 'p', 'agent', 999)",
        ada.id
    ))
    .await;
    let paths = ["/api/v1/stats", "/api/v1/banned_users/counts"];
    let unauthorized = (StatusCode::UNAUTHORIZED, json!({ "error": "Unauthorized" }));
    for path in paths {
        for k in [None, Some(games.key.as_str()), Some(token.as_str()), Some(key.as_str())] {
            assert_eq!(reply(&app, path, k).await, unauthorized, "{path} {k:?}");
        }
        assert_eq!(ada.browser.get(path).await.status, StatusCode::UNAUTHORIZED, "not staff: {path}");
    }

    site_role(&app, &ada, "reviewer").await;
    let r = ada.browser.get("/api/v1/stats?start_date=2026-06-01&end_date=2026-06-01&username=ada").await;
    assert_eq!((r.status, r.body.as_str()), (StatusCode::OK, "100"));
    assert!(r.headers[header::CONTENT_TYPE].to_str().unwrap().starts_with("text/plain"));
    assert_eq!(ada.browser.get("/api/v1/stats?user_email=ada@example.test").await.body, "100");
    let r = ada.browser.get("/api/v1/stats?username=nobody").await;
    assert_eq!((r.status, r.json()), (StatusCode::NOT_FOUND, json!({ "error": "User not found" })));
    let r = ada.browser.get("/api/v1/stats?start_date=junk").await;
    assert_eq!((r.status, r.json()), (StatusCode::UNPROCESSABLE_ENTITY, json!({ "error": "Invalid start_date" })));
    app.exec(&format!("INSERT INTO audit_log (action, target_user_id, detail) VALUES ('trust.set', {}, '{{\"to\":\"banned\"}}')", ada.id)).await;
    assert_eq!(ada.browser.get("/api/v1/banned_users/counts").await.json(), json!({ "day": 1, "week": 1, "month": 1 }));

    assert_eq!(reply(&app, "/api/v1/currently_hacking", None).await, (StatusCode::OK, json!({ "count": 0, "users": [] })));
    app.finish().await;
}

#[tokio::test]
async fn tokens_and_keys_get_300_requests_a_minute() {
    let app = TestApp::new().await;
    app.st.limits.stop_clock();
    // The buckets of an app's token, a person's key or token, and a program's key. One test address can't send all of
    // these over HTTP: the per-address limit would answer first.
    for bucket in [Bucket::ConnectRead, Bucket::ApiKey, Bucket::Program] {
        for i in 0..300 {
            assert!(app.st.limits.check(bucket, "one").is_ok(), "{bucket:?} {i}");
        }
    }
    app.finish().await;
}

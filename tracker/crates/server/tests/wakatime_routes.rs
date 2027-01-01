//! Hackatime's paths, codes, error bodies and field names: heartbeats, the WakaTime reads and `/api/summary`.

mod common;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use base64::Engine;
use common::review::{counted, person, Person};
use common::{Resp, TestApp};
use parallax_server::accounts;
use parallax_server::util::now;
use serde_json::{json, Value};

const DAY: f64 = 86_400.0;
const NOON_1_JUNE: f64 = 1_780_315_200.0; // 2026-06-01T12:00:00Z

async fn key(app: &TestApp, p: &Person<'_>) -> String {
    accounts::new_editor_key(&app.st, p.id).await.ok().unwrap()
}

async fn call(app: &TestApp, method: Method, path: &str, auth: Option<String>, body: Option<&str>) -> Resp {
    let mut req = Request::builder().method(method).uri(path).header(header::USER_AGENT, "wakatime/v1.102.1 (linux) vscode/1.95.0 vscode-wakatime/24.6.2");
    if let Some(auth) = auth {
        req = req.header(header::AUTHORIZATION, auth);
    }
    app.send(req.body(Body::from(body.unwrap_or_default().to_string())).unwrap()).await
}

async fn get(app: &TestApp, path: &str, key: &str) -> Resp {
    call(app, Method::GET, path, Some(format!("Bearer {key}")), None).await
}

async fn post(app: &TestApp, path: &str, key: &str, body: &Value) -> Resp {
    call(app, Method::POST, path, Some(format!("Bearer {key}")), Some(&body.to_string())).await
}

fn error(res: &Resp) -> (StatusCode, String) {
    (res.status, res.json()["error"].as_str().unwrap_or_default().to_string())
}

fn keys(v: &Value) -> Vec<&str> {
    let mut k: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    k.sort();
    k
}

#[tokio::test]
async fn heartbeats_answer_as_hackatime_does() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    let eve = person(&app, "Eve").await;
    let key = key(&app, &ada).await;
    app.exec(&format!("UPDATE users SET slack_id = 'U0ADA' WHERE id = {}", ada.id)).await;
    let t = now().floor() - 600.0;
    let beat = |n: f64| json!({ "time": t + n, "entity": "/x/a.rs", "project": "acme", "language": "Rust" });
    let one = "/api/hackatime/v1/users/current/heartbeats";

    let res = post(&app, one, &key, &beat(0.0)).await;
    assert_eq!(res.status, StatusCode::ACCEPTED, "{}", res.body);
    let got = res.json();
    assert_eq!((got["entity"].as_str(), got["project"].as_str(), got["time"].as_f64()), (Some("/x/a.rs"), Some("acme"), Some(t)));
    assert_eq!((got["user_id"].as_i64(), got["editor"].as_str(), &got["dependencies"]), (Some(ada.id), Some("vscode"), &json!([])));
    assert!(got["id"].is_string() && got["data"]["id"] == got["id"] && got["created_at"].is_string(), "{got}");

    // A time as text, and a list on the single path.
    assert_eq!(post(&app, one, &key, &json!([{ "time": (t + 1.0).to_string(), "entity": "b" }, beat(2.0)])).await.status, StatusCode::ACCEPTED);

    let bulk = format!("{one}.bulk");
    for (n, body) in [json!([beat(3.0), { "entity": "no time" }]), json!({ "heartbeats": [beat(4.0), { "entity": "no time" }] })].iter().enumerate() {
        let res = post(&app, &bulk, &key, body).await;
        assert_eq!(res.status, StatusCode::CREATED, "{n}: {}", res.body);
        let r = res.json()["responses"].clone();
        assert_eq!((r[0][1].as_i64(), r[0][0]["project"].as_str(), r[1][1].as_i64()), (Some(201), Some("acme"), Some(422)));
        assert_eq!(r[1][0]["type"], "HeartbeatIngest::InvalidHeartbeatTime");
    }
    assert_eq!(app.count("SELECT count(*) FROM heartbeats WHERE user_id = $1", ada.id).await, 4, "0, 1, 3 and 4");

    // Our own account by every name; nobody else's.
    for id in ["ada", "Ada", "U0ADA", &ada.id.to_string()] {
        for suffix in ["heartbeats", "heartbeats.bulk"] {
            let res = post(&app, &format!("/api/hackatime/v1/users/{id}/{suffix}"), &key, &beat(5.0)).await;
            assert!(res.status.is_success(), "{id} {suffix}: {}", res.body);
        }
    }
    for id in ["eve", &eve.id.to_string(), "nobody"] {
        for suffix in ["heartbeats", "heartbeats.bulk"] {
            let res = post(&app, &format!("/api/hackatime/v1/users/{id}/{suffix}"), &key, &beat(6.0)).await;
            assert_eq!(error(&res), (StatusCode::UNAUTHORIZED, "Unauthorized".into()), "{id}");
        }
    }
    assert_eq!(app.count("SELECT count(*) FROM heartbeats WHERE user_id = $1", eve.id).await, 0);

    let nothing = (StatusCode::BAD_REQUEST, "No data provided...".to_string());
    for (path, body) in [(one, json!({})), (one, json!([])), (bulk.as_str(), json!([])), (bulk.as_str(), json!({ "heartbeats": [] }))] {
        assert_eq!(error(&post(&app, path, &key, &body).await), nothing, "{path} {body}");
    }
    // More than Hackatime's 100 is still taken: installed relays drop a refused batch.
    let many: Vec<Value> = (0..101).map(|i| beat(10.0 + f64::from(i))).collect();
    assert_eq!(post(&app, &bulk, &key, &json!(many)).await.status, StatusCode::CREATED);
    let too_many = vec![json!({ "time": t }); 1001];
    assert_eq!(
        error(&post(&app, &bulk, &key, &json!(too_many)).await),
        (StatusCode::BAD_REQUEST, "Too many heartbeats in a single request (max 1000)".into())
    );

    // The key as Basic auth and in the address; no key and a wrong one.
    let basic = format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(&key));
    let body = beat(7.0).to_string();
    assert_eq!(call(&app, Method::POST, one, Some(basic), Some(&body)).await.status, StatusCode::ACCEPTED);
    assert_eq!(call(&app, Method::POST, &format!("{one}?api_key={key}"), None, Some(&body)).await.status, StatusCode::ACCEPTED);
    for auth in [None, Some("Bearer nope".to_string())] {
        assert_eq!(error(&call(&app, Method::POST, one, auth, Some(&body)).await), (StatusCode::UNAUTHORIZED, "Unauthorized".into()));
    }
    app.finish().await;
}

#[tokio::test]
async fn the_wakatime_reads_are_the_key_owners_own() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    let eve = person(&app, "Eve").await;
    let key = key(&app, &ada).await;
    app.exec(&format!("UPDATE users SET slack_id = 'U0ADA', timezone = 'UTC' WHERE id = {}", ada.id)).await;
    counted(&app, &ada, "ada/game", NOON_1_JUNE, NOON_1_JUNE + 3600.0).await;
    counted(&app, &ada, "ada/secret", NOON_1_JUNE + DAY, NOON_1_JUNE + DAY + 61.0).await;
    app.exec(&format!("UPDATE projects SET hidden = TRUE WHERE user_id = {} AND id = 'ada/secret'", ada.id)).await;
    let base = "/api/hackatime/v1/users";

    let me = get(&app, &format!("{base}/current"), &key).await.json();
    assert_eq!(
        keys(&me["data"]),
        ["created_at", "display_name", "full_name", "id", "modified_at", "photo", "plan", "timezone", "username"]
    );
    assert_eq!((me["data"]["id"].as_str(), me["data"]["username"].as_str(), me["data"]["plan"].as_str()), (Some(ada.id.to_string().as_str()), Some("ada"), Some("free")));
    for path in ["", "/summaries?start=2026-06-01&end=2026-06-02", "/statusbar/today"] {
        for id in ["ada", "U0ADA", &ada.id.to_string()] {
            assert_eq!(get(&app, &format!("{base}/{id}{path}"), &key).await.status, StatusCode::OK, "{id}{path}");
        }
        for id in ["eve", &eve.id.to_string()] {
            assert_eq!(error(&get(&app, &format!("{base}/{id}{path}"), &key).await), (StatusCode::UNAUTHORIZED, "Unauthorized".into()), "{id}{path}");
        }
        assert_eq!(call(&app, Method::GET, &format!("{base}/current{path}"), None, None).await.status, StatusCode::UNAUTHORIZED);
    }

    let res = get(&app, &format!("{base}/current/summaries?start=2026-05-31&end=2026-06-02"), &key).await;
    assert_eq!(res.headers[header::ACCESS_CONTROL_ALLOW_ORIGIN], "*");
    let s = res.json();
    assert_eq!(keys(&s), ["cumulative_total", "daily_average", "data", "end", "start"]);
    assert_eq!(keys(&s["cumulative_total"]), ["decimal", "digital", "hours", "minutes", "seconds", "text"]);
    assert_eq!((s["cumulative_total"]["seconds"].as_i64(), s["cumulative_total"]["text"].as_str()), (Some(3661), Some("1h 1m 1s")));
    assert_eq!(
        s["daily_average"],
        json!({ "holidays": 1, "days_including_holidays": 3, "days_minus_holidays": 2, "seconds": 1220,
                "seconds_including_other_language": 1220, "text": "20m 20s", "text_including_other_language": "20m 20s" })
    );
    let day = &s["data"][1];
    assert_eq!(
        keys(day),
        ["branches", "categories", "dependencies", "editors", "entities", "grand_total", "languages", "machines", "operating_systems", "projects", "range"]
    );
    assert_eq!(
        day["grand_total"],
        json!({ "total_seconds": 3600, "hours": 1, "minutes": 0, "seconds": 0, "digital": "01:00:00", "decimal": "1.00", "text": "1h" })
    );
    assert_eq!((day["projects"][0]["name"].as_str(), day["projects"][0]["percent"].as_f64()), (Some("ada/game"), Some(100.0)));
    assert_eq!(
        day["range"],
        json!({ "date": "2026-06-01", "start": "2026-06-01T00:00:00Z", "end": "2026-06-01T23:59:59Z", "text": "June 01, 2026", "timezone": "UTC" })
    );
    // The owner's own hidden project keeps its name.
    assert_eq!(s["data"][2]["projects"][0]["name"], "ada/secret");
    assert_eq!(s["data"][0]["grand_total"]["text"], "0s");
    let filtered = get(&app, &format!("{base}/current/summaries?start=2026-06-01&end=2026-06-02&project=ada%2Fsecret"), &key).await.json();
    assert_eq!(filtered["cumulative_total"]["seconds"], 61);

    for (query, message) in [
        ("start=2026-06-01", "start and end must be valid dates in YYYY-MM-DD format"),
        ("start=2026-6-1&end=2026-06-02", "start and end must be valid dates in YYYY-MM-DD format"),
        ("start=2026-06-02&end=2026-06-01", "end must not be before start"),
        ("start=2025-01-01&end=2026-01-02", "date range cannot exceed 366 days"),
        ("start=2026-06-01&end=2026-06-02&timezone=Mars/Base", "Invalid timezone"),
    ] {
        let res = get(&app, &format!("{base}/current/summaries?{query}"), &key).await;
        assert_eq!(error(&res), (StatusCode::BAD_REQUEST, message.into()), "{query}");
    }

    let today = format!("{base}/current/statusbar/today");
    assert_eq!(get(&app, &today, &key).await.json(), json!({ "data": { "grand_total": { "text": "Start coding!", "total_seconds": 0 } } }));
    let midnight = (now() / DAY).floor() * DAY;
    let spent = (now() - midnight).min(1200.0).floor();
    counted(&app, &ada, "ada/game", midnight, midnight + spent).await;
    app.exec(&format!("INSERT INTO goals (user_id, period, target_secs) VALUES ({}, 'day', 7200)", ada.id)).await;
    let bar = get(&app, &today, &key).await.json();
    assert_eq!(keys(&bar["data"]), ["goal", "grand_total"]);
    assert_eq!(keys(&bar["data"]["goal"]), ["complete", "completion_percent", "target_seconds", "tracked_seconds"]);
    assert!(bar["data"]["grand_total"]["text"].as_str().unwrap().ends_with(" / 2h goal"), "{bar}");

    let week = get(&app, &format!("{base}/current/stats/last_7_days"), &key).await.json()["data"].clone();
    assert_eq!(
        keys(&week),
        [
            "categories", "daily_average", "days_including_holidays", "editors", "end", "human_readable_daily_average", "human_readable_range",
            "human_readable_total", "is_coding_activity_visible", "is_other_usage_visible", "languages", "machines", "operating_systems",
            "projects", "range", "start", "status", "total_seconds", "user_id", "username"
        ]
    );
    assert_eq!((week["username"].as_str(), week["user_id"].as_str(), week["range"].as_str()), (Some("U0ADA"), Some("U0ADA"), Some("last_7_days")));
    assert_eq!(week["total_seconds"].as_f64(), Some(spent));
    assert_eq!((week["projects"][0]["name"].as_str(), week["machines"][0]["name"].as_str()), (Some("ada/game"), Some("laptop")));
    assert_eq!(week["categories"][0]["name"], "coding");
    app.finish().await;
}

#[tokio::test]
async fn summary_is_public_only_and_never_names_a_hidden_project() {
    let app = TestApp::new().await;
    let ada = person(&app, "Ada").await;
    counted(&app, &ada, "ada/game", NOON_1_JUNE, NOON_1_JUNE + 3600.0).await;
    counted(&app, &ada, "ada/secret", NOON_1_JUNE + 4000.0, NOON_1_JUNE + 4600.0).await;
    app.exec(&format!("UPDATE projects SET hidden = TRUE WHERE user_id = {} AND id = 'ada/secret'", ada.id)).await;
    app.exec(&format!("INSERT INTO heartbeats (user_id, time, entity_hash, language) VALUES ({}, {NOON_1_JUNE}, 'a', 'Rust')", ada.id)).await;
    let read = |query: String| {
        let app = &app;
        async move { call(app, Method::GET, &format!("/api/summary?{query}"), None, None).await }
    };

    let res = read(format!("user={}&start=2026-06-01&end=2026-06-01", ada.id)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert!(!res.body.contains("secret"), "{}", res.body);
    assert_eq!(
        res.json(),
        json!({
            "user_id": ada.id.to_string(), "from": "2026-06-01T00:00:00Z", "to": "2026-06-01T23:59:59Z",
            "projects": [{ "key": "ada/game", "total": 3600 }, { "key": "Private projects", "total": 600 }],
            "languages": [{ "key": "Rust", "total": 120 }],
            "editors": {}, "operating_systems": {}, "machines": {}, "categories": {}, "branches": {}, "entities": {}, "labels": {},
        })
    );
    let all = read("user_id=ada".into()).await.json();
    assert_eq!(all["user_id"], Value::Null);
    assert!(all["from"].as_str().unwrap() > "2024", "all time is the last two years: {all}");
    assert_eq!(read("user_id=ada&interval=today".into()).await.json()["projects"], json!([]));

    assert_eq!(error(&read(String::new()).await), (StatusCode::BAD_REQUEST, "Missing required parameter: user_id".into()));
    assert_eq!(error(&read("user_id=nobody".into()).await), (StatusCode::NOT_FOUND, "User not found".into()));
    assert_eq!(error(&read("user_id=ada&from=x&to=2026-06-01".into()).await), (StatusCode::BAD_REQUEST, "Invalid date range".into()));
    app.exec("UPDATE users SET is_public = FALSE").await;
    assert_eq!(error(&read("user_id=ada".into()).await), (StatusCode::FORBIDDEN, "User has disabled public stats".into()));
    app.exec("UPDATE users SET is_public = TRUE, trust = 'banned'").await;
    assert_eq!(error(&read("user_id=ada".into()).await), (StatusCode::NOT_FOUND, "User not found".into()));
    app.finish().await;
}

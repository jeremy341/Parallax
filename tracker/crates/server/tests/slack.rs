mod common;

use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, HeaderMap, Request, StatusCode};
use axum::Json;
use chrono::{Timelike, Utc};
use common::review::{counted, person, Person};
use common::{Resp, TestApp};
use parallax_server::slack::{send_due, signature};
use parallax_server::util::{now, urlenc};
use serde_json::{json, Value};

const SECRET: &str = "signing-secret";
const TOKEN: &str = "xoxb-test-token";

#[derive(Default)]
struct Fake {
    /// The `error` to answer with; none means the message is taken.
    error: Option<&'static str>,
    auth: Vec<String>,
    messages: Vec<Value>,
}

type Shared = Arc<Mutex<Fake>>;

async fn post_message(State(fake): State<Shared>, headers: HeaderMap, Json(body): Json<Value>) -> Json<Value> {
    let mut f = fake.lock().unwrap();
    f.auth.push(headers.get("authorization").and_then(|v| v.to_str().ok()).unwrap_or("").to_string());
    match f.error {
        Some(error) => Json(json!({ "ok": false, "error": error })),
        None => {
            f.messages.push(body);
            Json(json!({ "ok": true }))
        }
    }
}

async fn start() -> (TestApp, Shared) {
    let fake = Shared::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let router = axum::Router::new().route("/api/chat.postMessage", axum::routing::post(post_message)).with_state(fake.clone());
    tokio::spawn(async move { axum::serve(listener, router).await });
    let app = TestApp::with(&[
        ("PARALLAX_SLACK_SIGNING_SECRET", SECRET),
        ("PARALLAX_SLACK_BOT_TOKEN", TOKEN),
        ("PARALLAX_SLACK_URL", &url),
    ])
    .await;
    (app, fake)
}

async fn raw(app: &TestApp, body: String, at: i64, sig: &str) -> Resp {
    let req = Request::post("/api/slack/command")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header("x-slack-request-timestamp", at.to_string())
        .header("x-slack-signature", sig)
        .body(Body::from(body))
        .unwrap();
    app.send(req).await
}

/// A command as Slack would send it. `n` keeps two alike apart, as their `trigger_id` does.
async fn say(app: &TestApp, user: &str, text: &str) -> String {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let body = format!("team_id=T1&user_id={user}&command=%2Fparallax&text={}&trigger_id={n}", urlenc(text));
    let at = now() as i64;
    let res = raw(app, body.clone(), at, &signature(SECRET, &at.to_string(), body.as_bytes())).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let answer = res.json();
    assert_eq!(answer["response_type"], "ephemeral", "{answer}");
    answer["text"].as_str().unwrap().to_string()
}

async fn code(p: &mut Person<'_>) -> String {
    p.write("/api/app/slack/code", json!({})).await["code"].as_str().unwrap().to_string()
}

async fn worked(app: &TestApp, p: &Person<'_>, project: &str) {
    let end = now() - 60.0;
    counted(app, p, project, end - 1_800.0, end).await;
}

/// A zone where it is around `hour` now.
fn zone_at(hour: i64) -> String {
    let mut offset = hour - i64::from(Utc::now().hour());
    if offset > 14 {
        offset -= 24;
    }
    if offset < -12 {
        offset += 24;
    }
    format!("Etc/GMT{:+}", -offset)
}

#[tokio::test]
async fn without_both_secrets_there_is_no_slack() {
    let app = TestApp::with(&[("PARALLAX_SLACK_SIGNING_SECRET", SECRET)]).await;
    let mut ada = person(&app, "Ada").await;
    let at = now() as i64;
    let res = raw(&app, "text=today".into(), at, &signature(SECRET, &at.to_string(), b"text=today")).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(ada.read("/api/app/slack").await["available"], false);
    assert_eq!(ada.send("/api/app/slack/code", json!({})).await.status, StatusCode::NOT_FOUND);
    app.finish().await;
}

#[tokio::test]
async fn only_signed_recent_requests_are_answered_and_only_once() {
    let (app, _) = start().await;
    let body = "team_id=T1&user_id=U1&text=today".to_string();
    let at = now() as i64;
    let good = signature(SECRET, &at.to_string(), body.as_bytes());

    assert_eq!(raw(&app, body.clone(), at, "v0=00").await.status, StatusCode::UNAUTHORIZED);
    let other = signature("another secret", &at.to_string(), body.as_bytes());
    assert_eq!(raw(&app, body.clone(), at, &other).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(raw(&app, format!("{body}&x=1"), at, &good).await.status, StatusCode::UNAUTHORIZED);
    let old = signature(SECRET, &(at - 600).to_string(), body.as_bytes());
    assert_eq!(raw(&app, body.clone(), at - 600, &old).await.status, StatusCode::UNAUTHORIZED);

    assert_eq!(raw(&app, body.clone(), at, &good).await.status, StatusCode::OK);
    assert_eq!(raw(&app, body, at, &good).await.status, StatusCode::UNAUTHORIZED, "played again");
    let check = "token=x&ssl_check=1".to_string();
    let res = raw(&app, check.clone(), at, &signature(SECRET, &at.to_string(), check.as_bytes())).await;
    assert_eq!((res.status, res.body.as_str()), (StatusCode::OK, ""));
    app.finish().await;
}

#[tokio::test]
async fn a_code_links_one_slack_account_to_its_owner_once() {
    let (app, _) = start().await;
    let mut ada = person(&app, "Ada").await;
    let mut bob = person(&app, "Bob").await;
    app.exec(&format!("UPDATE users SET timezone = '{}' WHERE id = {}", zone_at(12), ada.id)).await;
    worked(&app, &ada, "ada/<game>").await;
    ada.write("/api/app/goals", json!({ "period": "day", "project": null, "target_minutes": 60 })).await;

    assert!(say(&app, "U1", "").await.contains("isn't linked"));
    let first = code(&mut ada).await;
    let second = code(&mut ada).await;
    assert!(say(&app, "U1", &format!("link {first}")).await.contains("wrong or has run out"), "replaced");
    assert!(say(&app, "U1", &format!("link {}", second.to_lowercase())).await.contains("@ada"));
    assert!(say(&app, "U2", &format!("link {second}")).await.contains("wrong or has run out"), "used up");

    let today = say(&app, "U1", "").await;
    assert_eq!(today, "Today: 30m counted.\n• Today's goal: 30m of 1h (50%)");
    // A project's name is not read as markup.
    ada.write("/api/app/goals", json!({ "period": "week", "project": "ada/<game>", "target_minutes": 60 })).await;
    let today = say(&app, "U1", "today").await;
    assert!(today.contains("ada/&lt;game&gt;") && !today.contains("<game>"), "{today}");
    // Another Slack account sees nothing of it.
    assert!(say(&app, "U2", "today").await.contains("isn't linked"));

    assert_eq!(ada.read("/api/app/slack").await["linked"], "U1");
    assert_eq!(bob.read("/api/app/slack").await["linked"], Value::Null);
    assert_eq!(bob.send("/api/app/slack/daily", json!({ "on": true })).await.status, StatusCode::CONFLICT);
    bob.write("/api/app/slack/unlink", json!({})).await;
    assert_eq!(ada.read("/api/app/slack").await["linked"], "U1");
    assert!(ada.get("/settings/export").await.body.contains("\"U1\""));

    ada.write("/api/app/slack/unlink", json!({})).await;
    assert!(say(&app, "U1", "today").await.contains("isn't linked"), "revoked");

    // An expired code is worth nothing.
    let late = code(&mut ada).await;
    app.exec("UPDATE slack_link_codes SET expires_at = now() - interval '1 second'").await;
    assert!(say(&app, "U3", &format!("link {late}")).await.contains("run out"));
    // Guessing is slowed.
    let mut last = String::new();
    for _ in 0..8 {
        last = say(&app, "U4", "link AAAAAAAAAA").await;
    }
    assert!(last.contains("Too many tries"), "{last}");
    app.finish().await;
}

#[tokio::test]
async fn the_evening_summary_goes_once_to_those_who_asked() {
    let (app, fake) = start().await;
    let mut ada = person(&app, "Ada").await;
    app.exec(&format!("UPDATE users SET timezone = '{}' WHERE id = {}", zone_at(22), ada.id)).await;
    worked(&app, &ada, "ada/game").await;
    let link = code(&mut ada).await;
    say(&app, "U1", &format!("link {link}")).await;

    assert_eq!(send_due(&app.st, now()).await.unwrap(), 0, "off until asked");
    say(&app, "U1", "daily on").await;

    app.exec(&format!("UPDATE users SET timezone = '{}' WHERE id = {}", zone_at(12), ada.id)).await;
    assert_eq!(send_due(&app.st, now()).await.unwrap(), 0, "not before the evening");
    app.exec(&format!("UPDATE users SET timezone = '{}' WHERE id = {}", zone_at(22), ada.id)).await;

    fake.lock().unwrap().error = Some("ratelimited");
    assert_eq!(send_due(&app.st, now()).await.unwrap(), 0);
    fake.lock().unwrap().error = None;
    assert_eq!(send_due(&app.st, now()).await.unwrap(), 1, "tried again");
    assert_eq!(send_due(&app.st, now()).await.unwrap(), 0, "once a day");
    let f = fake.lock().unwrap().messages.clone();
    assert_eq!(f.len(), 1);
    assert_eq!(f[0]["channel"], "U1");
    assert!(f[0]["text"].as_str().unwrap().contains("counted."));
    assert_eq!(fake.lock().unwrap().auth[0], format!("Bearer {TOKEN}"));

    // A person Slack can't reach is not tried again.
    app.exec("UPDATE slack_links SET daily_sent_on = NULL").await;
    fake.lock().unwrap().error = Some("account_inactive");
    send_due(&app.st, now()).await.unwrap();
    assert_eq!(ada.read("/api/app/slack").await["daily"], false);
    app.finish().await;
}

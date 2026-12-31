//! What the window in front was for: the person's own view, what a program gets and only after which consent page, and
//! that it changes no total. All data here is made up.

mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use common::review::{self, ago, date, Person, Program, H};
use common::{day_seconds, form, query_of, upload, user_id, Chain, Resp, TestApp};
use parallax_core::event::{Category, Event, Kind};
use parallax_core::pkce;
use parallax_server::util::{now, urlenc};
use serde_json::{json, Value};

const BACK: &str = "https://hours.example.com/callback";
const VERIFIER: &str = "a-verifier-of-at-least-forty-three-characters-000";

/// Ten minutes of editing from `start`, with `seen` written into the same log.
fn session(start: f64, seen: &[(f64, Category)]) -> Vec<Value> {
    let mut log = Chain::default();
    let mut left = seen.iter().peekable();
    let mut editing = Chain::default();
    editing.editing("game", start, start + 600.0);
    for e in editing.take() {
        let e: parallax_core::event::Event = serde_json::from_value(e).unwrap();
        while let Some(&(at, category)) = left.next_if(|s| s.0 < e.ts - start) {
            log.push(start + at, None, Kind::WindowKind { category: Some(category) });
        }
        log.push(e.ts, e.project.as_deref(), e.kind);
    }
    log.take()
}

#[tokio::test]
async fn a_person_sees_their_own_and_their_totals_stay_as_they_were() {
    let app = TestApp::new().await;
    let start = (now() / 86_400.0).floor() * 86_400.0 - 86_400.0 + 36_000.0;
    let day = |ts: f64| chrono::DateTime::from_timestamp(ts as i64, 0).unwrap().format("%Y-%m-%d").to_string();
    let today = format!("/api/app/windows?from={}&to={}", day(start), day(start));

    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    let ada_token = ada.pair("laptop").await;
    let mut bob = app.browser();
    bob.sign_in("Bob", "bob@example.test").await;
    let bob_token = bob.pair("desktop").await;
    // The same ten minutes, Ada with a video in front for two of them, design for three, and a meeting page before any
    // of it was counted.
    let seen = [(0.0, Category::Video), (120.0, Category::Design), (300.0, Category::Unknown)];
    for (token, events) in [(&ada_token, session(start, &seen)), (&bob_token, session(start, &[]))] {
        let res = upload(&app, token, events).await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    }
    let (ada_id, bob_id) = (user_id(&app, "ada").await, user_id(&app, "bob").await);
    let counted = day_seconds(&app, ada_id).await;
    assert!(!counted.is_empty());
    assert_eq!(counted, day_seconds(&app, bob_id).await, "window kinds change no total");

    let read = |body: String| serde_json::from_str::<Value>(&body).unwrap();
    let res = ada.get(&today).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let got = read(res.body);
    assert_eq!((got["ever"].as_bool(), got["counted_s"].as_u64(), got["known_s"].as_u64()), (Some(true), Some(600), Some(300)), "{got}");
    assert_eq!(got["hint"], json!([{ "id": "video", "seconds": 120 }]));
    assert_eq!(got["labels"], json!([{ "id": "design", "seconds": 180 }]));
    let got = read(ada.get(&format!("{today}&project=other")).await.body);
    assert_eq!((got["counted_s"].as_u64(), got["known_s"].as_u64()), (Some(0), Some(0)));

    // A day she had the setting, but nothing is known of, differs from never having had it.
    let got = read(ada.get("/api/app/windows?from=2020-01-01&to=2020-01-01").await.body);
    assert_eq!((got["ever"].as_bool(), got["known_s"].as_u64()), (Some(true), Some(0)));
    // Bob reads only his own: ten counted minutes and nothing about windows.
    let got = read(bob.get(&today).await.body);
    assert_eq!((got["ever"].as_bool(), got["hint"].clone(), got["labels"].clone()), (Some(false), json!([]), json!([])), "{got}");
    assert_eq!(app.browser().get(&today).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(ada.get("/api/app/windows?from=2020-01-01&to=2026-01-01").await.status, StatusCode::BAD_REQUEST);

    let export = read(ada.get("/settings/export").await.body);
    let kept = export["events"].as_array().unwrap().iter().filter(|e| e["event"]["kind"] == "window_kind").count();
    assert_eq!(kept, 3);
}

/// The person's own answer on the consent page, then the program trading its code. `told`: the form carries the field
/// that stands for the sentence about window kinds. Without it, it is what a page opened before that sentence sends.
#[allow(clippy::too_many_arguments)]
async fn answer_consent(app: &TestApp, p: &mut Person<'_>, program: &Program, projects: &[&str], from: &str, to: &str, told: bool) {
    let challenge = pkce::challenge(VERIFIER);
    let page = p
        .get(&format!(
            "/oauth/authorize?response_type=code&client_id={}&redirect_uri={}&scope=review&code_challenge={challenge}&code_challenge_method=S256",
            program.slug,
            urlenc(BACK)
        ))
        .await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains("name=\"window_terms\" value=\"1\"") && page.body.contains("video, social, game or chat"));
    let csrf = page.csrf();
    let names: Vec<String> = (0..projects.len()).map(|i| format!("pick{i}")).collect();
    let mut pairs = vec![
        ("csrf", csrf.as_str()),
        ("client_id", program.slug.as_str()),
        ("redirect_uri", BACK),
        ("response_type", "code"),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("scope", "review"),
        ("allow_from", from),
        ("allow_to", to),
        ("decision", "authorize"),
    ];
    pairs.extend(names.iter().map(String::as_str).zip(projects.iter().copied()));
    if told {
        pairs.push(("window_terms", "1"));
    }
    let res = p.browser.post("/oauth/authorize", &pairs).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let at = res.body.find("content=\"0;url=").expect("a page that moves on") + "content=\"0;url=".len();
    let to = res.body[at..].split('"').next().unwrap().replace("&#38;", "&").replace("&amp;", "&");
    let code = query_of(&to)["code"].clone();
    let body = form(&[
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("client_id", &program.slug),
        ("redirect_uri", BACK),
        ("code_verifier", VERIFIER),
    ]);
    let req = Request::post("/oauth/token")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(body))
        .unwrap();
    let res = app.send(req).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
}

async fn get(app: &TestApp, program: &Program, path: &str) -> Resp {
    review::api(app, program, &format!("/api/v1/program{path}"), None).await
}

async fn read(app: &TestApp, program: &Program, path: &str) -> Value {
    let res = get(app, program, path).await;
    assert_eq!(res.status, StatusCode::OK, "{path}: {}", res.body);
    res.json()
}

fn refused(res: &Resp, status: StatusCode, code: &str) {
    assert_eq!((res.status, res.json()["code"].as_str()), (status, Some(code)), "{}", res.body);
}

/// The days the person allows: ten days ago to two days ago.
fn days() -> String {
    format!("start={}&end={}", date(ago(10.0)), date(ago(2.0)))
}

/// An hour of `game`, two hours of `diary` after it, and half an hour of a hidden project, five days ago.
async fn worked(app: &TestApp, p: &Person<'_>) -> f64 {
    let at = ago(5.0) + 9.0 * H;
    review::counted(app, p, "game", at, at + H).await;
    review::counted(app, p, "diary", at + 2.0 * H, at + 4.0 * H).await;
    review::counted(app, p, "veiled", at + 5.0 * H, at + 5.5 * H).await;
    app.exec(&format!("UPDATE projects SET hidden = TRUE WHERE user_id = {} AND id = 'veiled'", p.id)).await;
    at
}

/// Window kind events as a tracker's upload would store them.
async fn windows_seen(app: &TestApp, user_id: i64, seen: &[(f64, Kind)]) {
    for (i, (ts, kind)) in seen.iter().enumerate() {
        let body = serde_json::to_string(&Event::new(*ts, None, kind.clone())).unwrap();
        app.exec(&format!(
            "INSERT INTO events (device_id, seq, ts, kind, body)
             SELECT id, {}, {ts}, '{}', '{body}'::jsonb FROM devices WHERE user_id = {user_id}",
            800_000 + i,
            kind.name()
        ))
        .await;
    }
}

fn in_front(category: Category) -> Kind {
    Kind::WindowKind { category: Some(category) }
}

#[tokio::test]
async fn window_kind_totals_go_only_to_programs_whose_consent_page_said_so() {
    let app = TestApp::new().await;
    let mut ada = review::person(&app, "Ada").await;
    let one = review::program(&app, "one").await;
    let at = worked(&app, &ada).await;
    // Ten minutes of video with input in them and design for the rest of `game`, video all through `diary`, with no
    // input, and a chat in the hidden project.
    let mut seen = vec![(at, in_front(Category::Video))];
    seen.extend((1..=10).map(|m| (at + 60.0 * f64::from(m), Kind::Present { input: None })));
    seen.push((at + 600.0, in_front(Category::Design)));
    seen.push((at + H, Kind::Idle {}));
    seen.push((at + 2.0 * H, in_front(Category::Video)));
    seen.push((at + 5.0 * H, in_front(Category::Chat)));
    windows_seen(&app, ada.id, &seen).await;
    let path = format!("/people/{}/windows?{}", ada.id, days());
    let (from, to) = (date(ago(10.0)), date(ago(2.0)));

    // A consent page without the sentence: the rest of the record opens, this does not.
    answer_consent(&app, &mut ada, &one, &["game"], &from, &to, false).await;
    read(&app, &one, &format!("/people/{}/time?{}", ada.id, days())).await;
    refused(&get(&app, &one, &path).await, StatusCode::FORBIDDEN, "not_allowed");
    // Allowing again without ticking carries the old window over as it was.
    answer_consent(&app, &mut ada, &one, &[], &from, &to, false).await;
    refused(&get(&app, &one, &path).await, StatusCode::FORBIDDEN, "not_allowed");

    answer_consent(&app, &mut ada, &one, &["game"], &from, &to, true).await;
    let found = read(&app, &one, &path).await;
    assert_eq!(found["projects"], json!(["game"]));
    assert_eq!((found["total_seconds"].as_u64(), found["known_seconds"].as_u64()), (Some(3600), Some(3600)), "{found}");
    assert_eq!(found["seconds"], json!({ "video": 600, "social": 0, "game": 0, "chat": 0 }), "no finer labels, no other project");
    // Nothing says when, which day, or anything else.
    let keys: Vec<&str> = found.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["end", "known_seconds", "projects", "seconds", "start", "total_seconds", "user_id"]);
    refused(&get(&app, &one, &format!("{path}&projects=diary")).await, StatusCode::FORBIDDEN, "not_allowed");
    refused(&get(&app, &one, &format!("/people/{}/windows?start={}&end={to}", ada.id, date(ago(30.0)))).await, StatusCode::FORBIDDEN, "not_allowed");
    let other = review::program(&app, "two").await;
    refused(&get(&app, &other, &path).await, StatusCode::NOT_FOUND, "not_found");

    // Told windows stay told through a later consent. `diary` is added by a page without the sentence, so it stays out,
    // though the rest of the API opens it.
    answer_consent(&app, &mut ada, &one, &["diary"], &from, &to, false).await;
    assert_eq!(read(&app, &one, &path).await["projects"], json!(["game"]));
    refused(&get(&app, &one, &format!("{path}&projects=diary")).await, StatusCode::FORBIDDEN, "not_allowed");
    answer_consent(&app, &mut ada, &one, &["diary", "game"], &from, &to, true).await;
    let found = read(&app, &one, &path).await;
    // The diary's two hours had a video in front and no input: known, but not video time.
    assert_eq!((found["total_seconds"].as_u64(), found["known_seconds"].as_u64()), (Some(10800), Some(10800)));
    assert_eq!(found["seconds"]["video"].as_u64(), Some(600));

    // Nothing known reads as nothing known, never as no video.
    app.exec("DELETE FROM events WHERE kind = 'window_kind'").await;
    let found = read(&app, &one, &path).await;
    assert_eq!((found["total_seconds"].as_u64(), found["known_seconds"].as_u64()), (Some(10800), Some(0)));

    for app in ada.read("/api/app/apps").await.as_array().unwrap() {
        ada.write("/api/app/apps/disconnect", json!({ "id": app["id"] })).await;
    }
    refused(&get(&app, &one, &path).await, StatusCode::NOT_FOUND, "not_found");
}

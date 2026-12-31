//! The program data API: only people who allowed the program, only the projects and dates they ticked, only the pictures
//! they sent. All data here is made up.

mod common;

use std::path::PathBuf;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use common::review::{self, ago, date, Person, Program, H};
use common::{form, query_of, Resp, TestApp};
use parallax_core::attest::PublicKey;
use parallax_core::event::{Category, Event, Kind};
use parallax_core::{claim, pkce};
use parallax_server::util::{now, urlenc};
use serde_json::{json, Value};

const BACK: &str = "https://hours.example.com/callback";
const VERIFIER: &str = "a-verifier-of-at-least-forty-three-characters-000";
const KEY: (&str, &str) = ("PARALLAX_SERVER_KEY", "k1:AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=");
const ROOT: &str = "/api/v1/program";

/// The person's own answer on the consent page, then the program trading its code.
async fn allow(app: &TestApp, p: &mut Person<'_>, program: &Program, scope: &str, projects: &[&str], from: &str, to: &str) {
    answer_consent(app, p, program, scope, projects, from, to, false).await
}

/// `told`: the form carries the field that stands for the sentence about window kinds. Without it, it is what a page
/// opened before that sentence existed sends.
#[allow(clippy::too_many_arguments)]
async fn answer_consent(app: &TestApp, p: &mut Person<'_>, program: &Program, scope: &str, projects: &[&str], from: &str, to: &str, told: bool) {
    let challenge = pkce::challenge(VERIFIER);
    let page = p
        .get(&format!(
            "/oauth/authorize?response_type=code&client_id={}&redirect_uri={}&scope={scope}&code_challenge={challenge}&code_challenge_method=S256",
            program.slug,
            urlenc(BACK)
        ))
        .await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    if scope.contains("review") {
        assert!(page.body.contains("name=\"window_terms\" value=\"1\"") && page.body.contains("video, social, game or chat"));
    }
    let csrf = page.csrf();
    let spaced = scope.replace('+', " ");
    let names: Vec<String> = (0..projects.len()).map(|i| format!("pick{i}")).collect();
    let mut pairs = vec![
        ("csrf", csrf.as_str()),
        ("client_id", program.slug.as_str()),
        ("redirect_uri", BACK),
        ("response_type", "code"),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("scope", spaced.as_str()),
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
    review::api(app, program, &format!("{ROOT}{path}"), None).await
}

async fn post(app: &TestApp, program: &Program, path: &str, body: Value) -> Resp {
    review::api(app, program, &format!("{ROOT}{path}"), Some(body)).await
}

async fn read(app: &TestApp, program: &Program, path: &str) -> Value {
    let res = get(app, program, path).await;
    assert_eq!(res.status, StatusCode::OK, "{path}: {}", res.body);
    res.json()
}

fn refused(res: &Resp, status: StatusCode, code: &str) {
    assert_eq!((res.status, res.json()["code"].as_str()), (status, Some(code)), "{}", res.body);
}

async fn disconnect_all(p: &mut Person<'_>) {
    for app in p.read("/api/app/apps").await.as_array().unwrap() {
        p.write("/api/app/apps/disconnect", json!({ "id": app["id"] })).await;
    }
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

#[tokio::test]
async fn a_key_reads_only_who_allowed_it_in_the_projects_and_dates_they_ticked() {
    let app = TestApp::new().await;
    let mut ada = review::person(&app, "Ada").await;
    let bob = review::person(&app, "Bob").await;
    let one = review::program(&app, "one").await;
    let two = review::program(&app, "two").await;
    let at = worked(&app, &ada).await;
    app.exec(&format!(
        "INSERT INTO events (device_id, seq, ts, kind, project, body)
         SELECT id, 900001, {at}, 'prompt', 'game', '{{\"words\": 4, \"text\": \"a private sentence\"}}'::jsonb
         FROM devices WHERE user_id = {}",
        ada.id
    ))
    .await;

    // A remote session during the diary's hours only.
    for (seq, ts, remote) in [(900002, at + 1.5 * H, "ssh"), (900003, at + 4.5 * H, "not_seen")] {
        app.exec(&format!(
            "INSERT INTO events (device_id, seq, ts, kind, body)
             SELECT id, {seq}, {ts}, 'environment', '{{\"vm\": \"none\", \"remote\": \"{remote}\"}}'::jsonb FROM devices WHERE user_id = {}",
            ada.id
        ))
        .await;
    }

    let key = read(&app, &one, "/key").await;
    assert_eq!((key["kind"].as_str(), key["program"]["slug"].as_str()), (Some("program_key"), Some("one")));
    assert_eq!(key["rate_limit"], json!({ "per_second": 20, "burst": 400 }));
    let res = app.api(Method::GET, &format!("{ROOT}/key"), None, Some(&ada.token)).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED, "{}", res.body);

    // Before anyone allows anything: the same answer for a person and for nobody.
    let person = format!("/people/{}", ada.id);
    let there = get(&app, &one, &format!("{person}/time?{}", days())).await;
    let gone = get(&app, &one, &format!("/people/999999/time?{}", days())).await;
    refused(&there, StatusCode::NOT_FOUND, "not_found");
    assert_eq!(there.body, gone.body);

    allow(&app, &mut ada, &one, "profile+review", &["game"], &date(ago(10.0)), &date(ago(2.0))).await;
    allow(&app, &mut ada, &two, "review", &["diary"], &date(ago(10.0)), &date(ago(2.0))).await;

    for by in [json!({ "id": ada.id }), json!({ "username": "Ada" }), json!({ "email": "ADA@example.test" })] {
        let res = post(&app, &one, "/people/lookup", by.clone()).await;
        assert_eq!(res.status, StatusCode::OK, "{by}: {}", res.body);
        assert_eq!(res.json()["id"], json!(ada.id));
        assert_eq!(res.json()["allowed"][0]["projects"], json!(["game"]));
    }
    // `two` was not allowed the profile, so the email finds nobody.
    let held = post(&app, &two, "/people/lookup", json!({ "email": "ada@example.test" })).await;
    let none = post(&app, &two, "/people/lookup", json!({ "email": "nobody@example.test" })).await;
    let other = post(&app, &two, "/people/lookup", json!({ "id": bob.id })).await;
    refused(&held, StatusCode::NOT_FOUND, "not_found");
    assert_eq!((&held.body, &held.body), (&none.body, &other.body));
    refused(&post(&app, &one, "/people/lookup", json!({ "id": ada.id, "username": "ada" })).await, StatusCode::BAD_REQUEST, "invalid");

    let time = read(&app, &one, &format!("{person}/time?{}", days())).await;
    assert_eq!(time["projects"], json!([{ "name": "game", "total_seconds": 3600 }]));
    assert_eq!(time["total_seconds"], json!(3600));
    let other = read(&app, &two, &format!("{person}/time?{}", days())).await;
    assert_eq!(other["total_seconds"], json!(7200));

    let timeline = get(&app, &one, &format!("{person}/timeline?{}", days())).await;
    assert_eq!(timeline.status, StatusCode::OK, "{}", timeline.body);
    for hidden in ["diary", "veiled", "private sentence", "laptop"] {
        assert!(!timeline.body.contains(hidden), "{hidden}: {}", timeline.body);
    }
    let stretches = timeline.json()["stretches"].as_array().unwrap().clone();
    assert_eq!(timeline.json()["environment"]["remote_sessions"], json!([]), "seen only during a project that was not allowed");
    let its_own = read(&app, &two, &format!("{person}/timeline?{}", days())).await;
    assert_eq!(its_own["environment"]["remote_sessions"], json!(["ssh"]));
    assert_eq!(stretches.len(), 1, "{stretches:?}");
    assert_eq!((stretches[0]["project"].as_str(), stretches[0]["computer"].as_i64()), (Some("game"), Some(1)));
    assert_eq!(stretches[0]["end_ms"].as_i64().unwrap() - stretches[0]["start_ms"].as_i64().unwrap(), 3_600_000);

    let checks = get(&app, &one, &format!("{person}/checks?{}", days())).await;
    assert_eq!(checks.status, StatusCode::OK, "{}", checks.body);
    assert!(!checks.body.contains("diary") && !checks.body.contains("private sentence"), "{}", checks.body);

    // Projects and days that were not ticked.
    for what in ["time", "timeline", "checks", "pictures"] {
        for query in [
            format!("{}&projects=diary", days()),
            format!("{}&projects=game,diary", days()),
            format!("{}&projects=veiled", days()),
            format!("start={}&end={}", date(ago(11.0)), date(ago(2.0))),
            format!("start={}&end={}", date(ago(10.0)), date(ago(1.0))),
        ] {
            refused(&get(&app, &one, &format!("{person}/{what}?{query}")).await, StatusCode::FORBIDDEN, "not_allowed");
        }
    }

    // A connection from before the page asked for projects and dates opens none of this.
    let three = review::program(&app, "three").await;
    review::connect(&app, &three, &ada, review::ALL).await;
    for what in ["time", "timeline", "checks", "pictures"] {
        refused(&get(&app, &three, &format!("{person}/{what}?{}", days())).await, StatusCode::FORBIDDEN, "not_allowed");
    }

    let logged = "SELECT count(DISTINCT detail->>'endpoint') FROM audit_log WHERE action = 'program.read' AND target_user_id = $1";
    assert_eq!(app.count(logged, ada.id).await, 4, "lookup, time, timeline, checks");

    // Taking the program off stops it at once.
    let apps = ada.read("/api/app/apps").await;
    let grant = apps.as_array().unwrap().iter().find(|a| a["app"] == "ONE").unwrap().clone();
    assert_eq!(grant["allowed"][0]["projects"], json!(["game"]));
    ada.write("/api/app/apps/disconnect", json!({ "id": grant["id"] })).await;
    for what in ["time", "timeline", "checks", "pictures"] {
        refused(&get(&app, &one, &format!("{person}/{what}?{}", days())).await, StatusCode::NOT_FOUND, "not_found");
    }
    refused(&post(&app, &one, "/people/lookup", json!({ "id": ada.id })).await, StatusCode::NOT_FOUND, "not_found");

    // Connecting again starts with what is ticked now, not with what was there before.
    allow(&app, &mut ada, &one, "review", &[], &date(ago(10.0)), &date(ago(2.0))).await;
    refused(&get(&app, &one, &format!("{person}/time?{}", days())).await, StatusCode::FORBIDDEN, "not_allowed");

    app.st.limits.stop_clock();
    let mut limited = false;
    for _ in 0..700 {
        let res = get(&app, &two, "/key").await;
        if res.status == StatusCode::TOO_MANY_REQUESTS {
            limited = true;
            break;
        }
        assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    }
    assert!(limited, "the key has a rate limit");
    app.finish().await;
}

#[tokio::test]
async fn a_window_is_final_only_when_every_computer_has_sent_past_it() {
    let app = TestApp::new().await;
    let mut ada = review::person(&app, "Ada").await;
    let one = review::program(&app, "one").await;
    worked(&app, &ada).await;
    allow(&app, &mut ada, &one, "review", &["game"], &date(ago(10.0)), &date(ago(2.0))).await;
    let time = format!("/people/{}/time?{}", ada.id, days());
    let finished = || async { read(&app, &one, &time).await["final"].as_bool().unwrap() };

    assert!(!finished().await, "nothing has arrived from the computer");
    app.exec(&format!("UPDATE devices SET last_event_ts = {} WHERE user_id = {}", now(), ada.id)).await;
    assert!(finished().await);

    // Sent to the end of the window, but not far enough past it.
    let end = ago(1.0);
    app.exec(&format!("UPDATE devices SET last_event_ts = {} WHERE user_id = {}", end + H, ada.id)).await;
    assert!(!finished().await);
    app.exec(&format!("UPDATE devices SET last_event_ts = {} WHERE user_id = {}", now(), ada.id)).await;

    // A second computer that has been silent since before the window ended.
    ada.browser.pair("desktop").await;
    app.exec(&format!(
        "UPDATE devices SET created_at = to_timestamp({}), last_event_ts = {} WHERE user_id = {} AND name = 'desktop'",
        ago(20.0),
        ago(8.0),
        ada.id
    ))
    .await;
    assert!(!finished().await);
    app.exec(&format!("UPDATE devices SET revoked_at = now() WHERE user_id = {} AND name = 'desktop'", ada.id)).await;
    assert!(finished().await, "a computer signed out is not waited for");
    app.finish().await;
}

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A request for ten minutes from `at`, with one picture uploaded and, when `send` is given, handed over that way.
async fn picture(app: &TestApp, p: &Person<'_>, at: f64, send: Option<Option<Value>>) -> (i64, i64) {
    let c = app.st.pool.get().await.unwrap();
    let request: i64 = c
        .query_one(
            &format!(
                "INSERT INTO proof_requests (user_id, device_id, reason, day, start_ts, end_ts, due_ts)
                 SELECT user_id, id, 'random', date '2026-01-01' + {}, {at}, {}, {} FROM devices WHERE user_id = {} ORDER BY id LIMIT 1 RETURNING id",
                // One request a day for each reason, so each gets a day of its own.
                at as i64 % 100_000,
                at + 600.0,
                now() + 86_400.0,
                p.id
            ),
            &[],
        )
        .await
        .unwrap()
        .get(0);
    let at_ms = (at * 1000.0) as i64 + 1000;
    // Sending needs two.
    for (n, moment) in [at_ms, at_ms + 10_000].iter().enumerate() {
        let bytes = [b"\x89PNG\r\n\x1a\n".as_slice(), format!("picture {request} {n}").as_bytes()].concat();
        let req = Request::put(format!("/api/v1/proof/{request}/pictures/{moment}"))
            .header(header::AUTHORIZATION, format!("Bearer {}", p.token))
            .body(Body::from(bytes))
            .unwrap();
        let res = app.send(req).await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    }
    if let Some(body) = send {
        let res = app.api(Method::POST, &format!("/api/v1/proof/{request}/send"), body, Some(&p.token)).await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    }
    (request, at_ms)
}

#[tokio::test]
async fn only_pictures_sent_as_fetchable_and_taken_on_an_allowed_project_are_given() {
    let folder = Folder(std::env::temp_dir().join(format!("parallax-program-test-{}-{}", std::process::id(), now() as u64)));
    let app = TestApp::with(&[("PARALLAX_PROOF_DIR", folder.0.to_str().unwrap())]).await;
    let mut ada = review::person(&app, "Ada").await;
    let one = review::program(&app, "one").await;
    let two = review::program(&app, "two").await;
    let at = worked(&app, &ada).await;
    allow(&app, &mut ada, &one, "review", &["game"], &date(ago(10.0)), &date(ago(2.0))).await;
    allow(&app, &mut ada, &two, "review", &["diary"], &date(ago(10.0)), &date(ago(2.0))).await;

    let terms = Some(Some(json!({ "terms": 1 })));
    let shown = picture(&app, &ada, at + 60.0, terms.clone()).await;
    let old_app = picture(&app, &ada, at + 900.0, Some(None)).await;
    let kept_back = picture(&app, &ada, at + 1800.0, None).await;
    let other_work = picture(&app, &ada, at + 2.0 * H + 60.0, terms).await;

    let person = format!("/people/{}", ada.id);
    let list = read(&app, &one, &format!("{person}/pictures?{}", days())).await;
    let listed: Vec<i64> = list["pictures"].as_array().unwrap().iter().map(|p| p["request"].as_i64().unwrap()).collect();
    assert_eq!(listed, [shown.0, shown.0], "{list}");
    assert_eq!(list["pictures"][0]["type"], "picture");

    let res = get(&app, &one, &format!("{person}/pictures/{}/{}", shown.0, shown.1)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert!(res.body.contains(&format!("picture {} 0", shown.0)));
    assert_eq!(res.headers[header::CONTENT_TYPE], "image/png");
    assert_eq!(res.headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(res.headers[header::CACHE_CONTROL], "no-store");

    for (request, at_ms) in [old_app, kept_back, other_work] {
        let res = get(&app, &one, &format!("{person}/pictures/{request}/{at_ms}")).await;
        refused(&res, StatusCode::NOT_FOUND, "not_found");
    }
    // The other program sees the picture of its own project and not this one.
    assert_eq!(get(&app, &two, &format!("{person}/pictures/{}/{}", other_work.0, other_work.1)).await.status, StatusCode::OK);
    refused(&get(&app, &two, &format!("{person}/pictures/{}/{}", shown.0, shown.1)).await, StatusCode::NOT_FOUND, "not_found");

    disconnect_all(&mut ada).await;
    for program in [&one, &two] {
        let res = get(&app, program, &format!("{person}/pictures/{}/{}", shown.0, shown.1)).await;
        refused(&res, StatusCode::NOT_FOUND, "not_found");
    }
    app.finish().await;
}

#[tokio::test]
async fn a_claim_freezes_the_window_once_for_each_ref_and_says_when_it_no_longer_matches() {
    let app = TestApp::with(&[KEY]).await;
    let mut ada = review::person(&app, "Ada").await;
    let one = review::program(&app, "one").await;
    let two = review::program(&app, "two").await;
    let at = worked(&app, &ada).await;
    let (from, to) = (date(ago(10.0)), date(ago(2.0)));
    let body = |external: &str, projects: &[&str], hours: Option<f64>| {
        let mut body = json!({ "user": "ada", "projects": projects, "start": from, "end": to, "external_ref": external });
        if let Some(hours) = hours {
            body["hours_claimed"] = json!(hours);
        }
        body
    };
    refused(&post(&app, &one, "/claims", body("ship-1", &["game"], None)).await, StatusCode::NOT_FOUND, "not_found");
    allow(&app, &mut ada, &one, "review", &["game"], &from, &to).await;
    allow(&app, &mut ada, &two, "review", &["game"], &from, &to).await;

    let res = post(&app, &one, "/claims", body("ship-1", &["game"], Some(2.0))).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let first = res.json();
    assert_eq!((first["counted_secs"].as_i64(), first["still_matches"].as_bool()), (Some(3600), Some(true)));
    let keys: Vec<PublicKey> =
        serde_json::from_value(app.api(Method::GET, "/api/v1/keys", None, None).await.json()["keys"].clone()).unwrap();
    let signed = serde_json::from_value(json!({
        "claim": first["claim"], "hash": first["hash"], "key_id": first["key_id"], "signature": first["signature"],
    }))
    .unwrap();
    let said = claim::verify(&signed, &keys).unwrap();
    assert_eq!((said["type"].as_str(), said["external_ref"].as_str()), (Some(claim::TYPE), Some("ship-1")));
    assert_eq!((said["claimed_secs"].as_i64(), said["counted_secs"].as_i64()), (Some(7200), Some(3600)));
    assert!(said["submission"].is_null());
    assert!(!first["claim"].as_str().unwrap().contains("diary"));

    let again = post(&app, &one, "/claims", body("ship-1", &["game"], Some(2.0))).await;
    assert_eq!((again.status, again.json()["id"].clone()), (StatusCode::OK, first["id"].clone()), "{}", again.body);
    assert_eq!(again.json()["claim"], first["claim"]);
    refused(&post(&app, &one, "/claims", body("ship-1", &["game"], Some(3.0))).await, StatusCode::CONFLICT, "conflict");
    refused(&post(&app, &one, "/claims", body("ship-2", &["diary"], None)).await, StatusCode::FORBIDDEN, "not_allowed");
    let mut outside = body("ship-2", &["game"], None);
    outside["start"] = json!(date(ago(11.0)));
    refused(&post(&app, &one, "/claims", outside).await, StatusCode::FORBIDDEN, "not_allowed");

    // The same ref is another program's own, and neither is told about the other's claim.
    let theirs = post(&app, &two, "/claims", body("ship-1", &["game"], None)).await;
    assert_eq!(theirs.status, StatusCode::CREATED, "{}", theirs.body);
    assert_eq!(theirs.json()["overlaps"], json!([]));
    let path = format!("/claims/{}", first["id"]);
    refused(&get(&app, &two, &path).await, StatusCode::NOT_FOUND, "not_found");
    assert_eq!(read(&app, &one, &path).await["overlaps"], json!([]));
    // Its own second claim on the same minutes is named.
    let second = post(&app, &one, "/claims", body("ship-2", &["game"], None)).await;
    assert_eq!(second.json()["overlaps"], json!([first["id"]]), "{}", second.body);

    review::counted(&app, &ada, "game", at + 7.0 * H, at + 8.0 * H).await;
    let now_read = read(&app, &one, &path).await;
    assert_eq!((now_read["counted_now_secs"].as_i64(), now_read["still_matches"].as_bool()), (Some(7200), Some(false)));
    assert_eq!(now_read["claim"], first["claim"]);

    let export = ada.get("/settings/export").await;
    assert!(export.body.contains("program_claims") && export.body.contains("ship-2"), "{}", export.status);

    disconnect_all(&mut ada).await;
    refused(&get(&app, &one, &path).await, StatusCode::NOT_FOUND, "not_found");
    app.finish().await;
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
    allow(&app, &mut ada, &one, "review", &["game"], &from, &to).await;
    read(&app, &one, &format!("/people/{}/time?{}", ada.id, days())).await;
    refused(&get(&app, &one, &path).await, StatusCode::FORBIDDEN, "not_allowed");
    // Allowing again without ticking carries the old window over as it was.
    allow(&app, &mut ada, &one, "review", &[], &from, &to).await;
    refused(&get(&app, &one, &path).await, StatusCode::FORBIDDEN, "not_allowed");

    answer_consent(&app, &mut ada, &one, "review", &["game"], &from, &to, true).await;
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
    allow(&app, &mut ada, &one, "review", &["diary"], &from, &to).await;
    assert_eq!(read(&app, &one, &path).await["projects"], json!(["game"]));
    refused(&get(&app, &one, &format!("{path}&projects=diary")).await, StatusCode::FORBIDDEN, "not_allowed");
    answer_consent(&app, &mut ada, &one, "review", &["diary", "game"], &from, &to, true).await;
    let found = read(&app, &one, &path).await;
    // The diary's two hours had a video in front and no input: known, but not video time.
    assert_eq!((found["total_seconds"].as_u64(), found["known_seconds"].as_u64()), (Some(10800), Some(10800)));
    assert_eq!(found["seconds"]["video"].as_u64(), Some(600));

    // Nothing known reads as nothing known, never as no video.
    app.exec("DELETE FROM events WHERE kind = 'window_kind'").await;
    let found = read(&app, &one, &path).await;
    assert_eq!((found["total_seconds"].as_u64(), found["known_seconds"].as_u64()), (Some(10800), Some(0)));

    disconnect_all(&mut ada).await;
    refused(&get(&app, &one, &path).await, StatusCode::NOT_FOUND, "not_found");
}

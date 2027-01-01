//! The program data API: only people who allowed the program, their record only after the approval page said what
//! `review` covers, never a hidden project, only the pictures they sent. All data here is made up.

mod common;

use std::path::PathBuf;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use common::review::{self, ago, allow, consent, date, Person, Program, H};
use common::{Resp, TestApp};
use parallax_core::attest::PublicKey;
use parallax_core::claim;
use parallax_server::{db, programs};
use parallax_server::util::now;
use serde_json::{json, Value};

const KEY: (&str, &str) = ("PARALLAX_SERVER_KEY", "k1:AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=");
const ROOT: &str = "/api/v1/program";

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

/// Days that hold what `worked` counted.
fn days() -> String {
    format!("start={}&end={}", date(ago(10.0)), date(ago(2.0)))
}

/// What reads a person's record, with no project named.
const READS: [&str; 5] = ["time", "timeline", "checks", "pictures", "windows"];

async fn hide(app: &TestApp, p: &Person<'_>, project: &str) {
    app.exec(&format!("UPDATE projects SET hidden = TRUE WHERE user_id = {} AND id = '{project}'", p.id)).await;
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
async fn a_key_reads_only_who_allowed_it_and_never_a_hidden_project() {
    let app = TestApp::new().await;
    let mut ada = review::person(&app, "Ada").await;
    let mut bob = review::person(&app, "Bob").await;
    let one = review::program(&app, "one").await;
    let two = review::program(&app, "two").await;
    let at = worked(&app, &ada).await;
    // Work from long before anyone connected, and from today.
    review::counted(&app, &ada, "old", ago(40.0), ago(40.0) + H).await;
    review::counted(&app, &ada, "fresh", ago(0.0), ago(0.0) + 60.0).await;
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

    allow(&app, &mut ada, &one, "profile+review").await;
    // `two` has only `review`.
    allow(&app, &mut ada, &two, "review").await;

    for by in [json!({ "id": ada.id }), json!({ "username": "Ada" }), json!({ "email": "ADA@example.test" })] {
        let res = post(&app, &one, "/people/lookup", by.clone()).await;
        assert_eq!(res.status, StatusCode::OK, "{by}: {}", res.body);
        assert_eq!(res.json()["id"], json!(ada.id));
        assert_eq!(res.json()["record_open"], json!(true));
        assert!(res.json().get("allowed").is_none(), "{}", res.body);
    }
    // `two` was not allowed the profile, so the email finds nobody.
    let held = post(&app, &two, "/people/lookup", json!({ "email": "ada@example.test" })).await;
    let none = post(&app, &two, "/people/lookup", json!({ "email": "nobody@example.test" })).await;
    let other = post(&app, &two, "/people/lookup", json!({ "id": bob.id })).await;
    refused(&held, StatusCode::NOT_FOUND, "not_found");
    assert_eq!((&held.body, &held.body), (&none.body, &other.body));
    refused(&post(&app, &one, "/people/lookup", json!({ "id": ada.id, "username": "ada" })).await, StatusCode::BAD_REQUEST, "invalid");

    // With no project named, every one that isn't hidden is listed, also one with no time in these dates.
    let time = read(&app, &two, &format!("{person}/time?{}", days())).await;
    assert_eq!(
        time["projects"],
        json!([
            { "name": "diary", "total_seconds": 7200 }, { "name": "fresh", "total_seconds": 0 },
            { "name": "game", "total_seconds": 3600 }, { "name": "old", "total_seconds": 0 },
        ])
    );
    assert_eq!(time["total_seconds"], json!(10800));
    // Dates from before the connection and today.
    let all = read(&app, &one, &format!("{person}/time?start={}&end={}", date(ago(40.0)), date(ago(0.0)))).await;
    assert_eq!(all["total_seconds"], json!(10800 + 3600 + 60), "{all}");
    let named = read(&app, &one, &format!("{person}/time?{}&projects=game", days())).await;
    assert_eq!(named["projects"], json!([{ "name": "game", "total_seconds": 3600 }]));

    let timeline = get(&app, &one, &format!("{person}/timeline?{}&projects=game", days())).await;
    assert_eq!(timeline.status, StatusCode::OK, "{}", timeline.body);
    for hidden in ["diary", "veiled", "private sentence", "laptop"] {
        assert!(!timeline.body.contains(hidden), "{hidden}: {}", timeline.body);
    }
    let stretches = timeline.json()["stretches"].as_array().unwrap().clone();
    assert_eq!(timeline.json()["environment"]["remote_sessions"], json!([]), "seen only during a project that was not asked about");
    let whole = get(&app, &one, &format!("{person}/timeline?{}", days())).await;
    assert!(!whole.body.contains("veiled") && !whole.body.contains("private sentence"), "{}", whole.body);
    assert_eq!(whole.json()["environment"]["remote_sessions"], json!(["ssh"]));
    assert_eq!(stretches.len(), 1, "{stretches:?}");
    assert_eq!((stretches[0]["project"].as_str(), stretches[0]["computer"].as_i64()), (Some("game"), Some(1)));
    assert_eq!(stretches[0]["end_ms"].as_i64().unwrap() - stretches[0]["start_ms"].as_i64().unwrap(), 3_600_000);

    let checks = get(&app, &one, &format!("{person}/checks?{}", days())).await;
    assert_eq!(checks.status, StatusCode::OK, "{}", checks.body);
    assert!(!checks.body.contains("veiled") && !checks.body.contains("private sentence"), "{}", checks.body);

    // A hidden project reads as one that does not exist.
    for what in READS {
        let ask = |projects: &str| format!("{person}/{what}?{}&projects={projects}", days());
        let hidden = get(&app, &one, &ask("veiled")).await;
        let missing = get(&app, &one, &ask("nothing")).await;
        let mixed = get(&app, &one, &ask("game,veiled")).await;
        refused(&hidden, StatusCode::FORBIDDEN, "not_allowed");
        assert_eq!((&hidden.body, &hidden.body), (&missing.body, &mixed.body), "{what}");
        refused(&get(&app, &one, &ask("")).await, StatusCode::BAD_REQUEST, "invalid");
        let long = format!("{person}/{what}?start={}&end={}", date(ago(400.0)), date(ago(0.0)));
        refused(&get(&app, &one, &long).await, StatusCode::BAD_REQUEST, "invalid");
    }

    // An account with no projects answers with nothing.
    allow(&app, &mut bob, &one, "review").await;
    for what in READS {
        let got = read(&app, &one, &format!("/people/{}/{what}?{}", bob.id, days())).await;
        if what != "pictures" && what != "checks" {
            assert_eq!(got["total_seconds"], json!(0), "{what}: {got}");
        }
    }

    // A project hidden later is gone from every read.
    hide(&app, &ada, "diary").await;
    let time = read(&app, &one, &format!("{person}/time?{}", days())).await;
    assert_eq!(time["total_seconds"], json!(3600));
    for what in READS {
        let res = get(&app, &one, &format!("{person}/{what}?{}", days())).await;
        assert_eq!(res.status, StatusCode::OK, "{what}: {}", res.body);
        assert!(!res.body.contains("diary"), "{what}: {}", res.body);
        let res = get(&app, &one, &format!("{person}/{what}?{}&projects=diary", days())).await;
        refused(&res, StatusCode::FORBIDDEN, "not_allowed");
    }

    let logged = "SELECT count(DISTINCT detail->>'endpoint') FROM audit_log WHERE action = 'program.read' AND target_user_id = $1";
    assert_eq!(app.count(logged, ada.id).await, 6, "lookup, time, timeline, checks, pictures, windows");

    // Taking the program off stops it at once.
    let apps = ada.read("/api/app/apps").await;
    let grant = apps.as_array().unwrap().iter().find(|a| a["app"] == "ONE").unwrap().clone();
    assert_eq!(grant["record_open"], json!(true));
    assert!(grant.get("allowed").is_none(), "{grant}");
    ada.write("/api/app/apps/disconnect", json!({ "id": grant["id"] })).await;
    for what in READS {
        refused(&get(&app, &one, &format!("{person}/{what}?{}", days())).await, StatusCode::NOT_FOUND, "not_found");
    }
    refused(&post(&app, &one, "/people/lookup", json!({ "id": ada.id })).await, StatusCode::NOT_FOUND, "not_found");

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
async fn the_approval_page_lists_permissions_only() {
    let app = TestApp::new().await;
    let mut ada = review::person(&app, "Ada").await;
    let one = review::program(&app, "one").await;
    worked(&app, &ada).await;
    let page = |scope: &str| {
        format!(
            "/oauth/authorize?response_type=code&client_id={}&redirect_uri=https://hours.example.com/callback&scope={scope}\
             &from=2026-01-01&to=2026-02-01",
            one.slug
        )
    };
    let body = ada.get(&page("review")).await.body;
    for part in ["Your whole record, for review", "except hidden ones, on any date", "name=\"review_terms\" value=\"1\""] {
        assert!(body.contains(part), "no {part}: {body}");
    }
    for gone in ["checkbox", "type=\"date\"", "diary", "veiled", "2026-01-01", "fieldset"] {
        assert!(!body.contains(gone), "{gone}: {body}");
    }
    assert!(!ada.get(&page("profile")).await.body.contains("review_terms"));
    app.finish().await;
}

#[tokio::test]
async fn a_window_is_final_only_when_every_computer_has_sent_past_it() {
    let app = TestApp::new().await;
    let mut ada = review::person(&app, "Ada").await;
    let one = review::program(&app, "one").await;
    worked(&app, &ada).await;
    allow(&app, &mut ada, &one, "review").await;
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
async fn only_pictures_sent_as_fetchable_and_taken_on_a_visible_project_are_given() {
    let folder = Folder(std::env::temp_dir().join(format!("parallax-program-test-{}-{}", std::process::id(), now() as u64)));
    let app = TestApp::with(&[("PARALLAX_PROOF_DIR", folder.0.to_str().unwrap())]).await;
    let mut ada = review::person(&app, "Ada").await;
    let one = review::program(&app, "one").await;
    let at = worked(&app, &ada).await;
    allow(&app, &mut ada, &one, "review").await;

    let terms = Some(Some(json!({ "terms": 1 })));
    let shown = picture(&app, &ada, at + 60.0, terms.clone()).await;
    let old_app = picture(&app, &ada, at + 900.0, Some(None)).await;
    let kept_back = picture(&app, &ada, at + 1800.0, None).await;
    let diary = picture(&app, &ada, at + 2.0 * H + 60.0, terms.clone()).await;
    let veiled = picture(&app, &ada, at + 5.0 * H + 60.0, terms).await;

    let person = format!("/people/{}", ada.id);
    let listed = |list: Value| -> Vec<i64> { list["pictures"].as_array().unwrap().iter().map(|p| p["request"].as_i64().unwrap()).collect() };
    let list = read(&app, &one, &format!("{person}/pictures?{}", days())).await;
    assert_eq!(list["pictures"][0]["type"], "picture");
    assert_eq!(listed(list), [shown.0, shown.0, diary.0, diary.0]);
    let of_game = read(&app, &one, &format!("{person}/pictures?{}&projects=game", days())).await;
    assert_eq!(listed(of_game), [shown.0, shown.0]);

    let res = get(&app, &one, &format!("{person}/pictures/{}/{}", shown.0, shown.1)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert!(res.body.contains(&format!("picture {} 0", shown.0)));
    assert_eq!(res.headers[header::CONTENT_TYPE], "image/png");
    assert_eq!(res.headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(res.headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(get(&app, &one, &format!("{person}/pictures/{}/{}", diary.0, diary.1)).await.status, StatusCode::OK);

    for (request, at_ms) in [old_app, kept_back, veiled] {
        let res = get(&app, &one, &format!("{person}/pictures/{request}/{at_ms}")).await;
        refused(&res, StatusCode::NOT_FOUND, "not_found");
    }
    hide(&app, &ada, "diary").await;
    refused(&get(&app, &one, &format!("{person}/pictures/{}/{}", diary.0, diary.1)).await, StatusCode::NOT_FOUND, "not_found");
    assert_eq!(listed(read(&app, &one, &format!("{person}/pictures?{}", days())).await), [shown.0, shown.0]);

    // A connection approved on the old text is given none.
    app.exec("UPDATE app_grants SET review_terms = 0").await;
    let res = get(&app, &one, &format!("{person}/pictures/{}/{}", shown.0, shown.1)).await;
    refused(&res, StatusCode::FORBIDDEN, "not_allowed");
    refused(&get(&app, &one, &format!("{person}/pictures?{}", days())).await, StatusCode::FORBIDDEN, "not_allowed");

    disconnect_all(&mut ada).await;
    let res = get(&app, &one, &format!("{person}/pictures/{}/{}", shown.0, shown.1)).await;
    refused(&res, StatusCode::NOT_FOUND, "not_found");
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
    allow(&app, &mut ada, &one, "review").await;
    allow(&app, &mut ada, &two, "review").await;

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
    let hidden = post(&app, &one, "/claims", body("ship-3", &["veiled"], None)).await;
    let missing = post(&app, &one, "/claims", body("ship-3", &["nothing"], None)).await;
    refused(&hidden, StatusCode::FORBIDDEN, "not_allowed");
    assert_eq!(hidden.body, missing.body);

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

    // A claim made about a project stays readable after it is merged into another, which can't be claimed by the old
    // name, and goes when the project it is now part of is hidden.
    let res = post(&app, &one, "/claims", body("ship-4", &["diary"], None)).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let diary = format!("/claims/{}", res.json()["id"]);
    app.exec(&format!("INSERT INTO project_aliases (user_id, alias, canonical) VALUES ({}, 'diary', 'game')", ada.id)).await;
    assert_eq!(read(&app, &one, &diary).await["projects"], json!(["game"]));
    refused(&post(&app, &one, "/claims", body("ship-5", &["diary"], None)).await, StatusCode::FORBIDDEN, "not_allowed");
    app.exec(&format!("DELETE FROM project_aliases WHERE user_id = {}", ada.id)).await;
    hide(&app, &ada, "diary").await;
    let res = get(&app, &one, &diary).await;
    refused(&res, StatusCode::FORBIDDEN, "not_allowed");
    assert_eq!(res.body, missing.body);

    disconnect_all(&mut ada).await;
    refused(&get(&app, &one, &path).await, StatusCode::NOT_FOUND, "not_found");
    app.finish().await;
}

/// Every read of `ada`'s record, and claims new and old, are refused, and the program is told the record is closed.
async fn closed(app: &TestApp, ada: &mut Person<'_>, program: &Program, claim: &str, picture: (i64, i64)) {
    let person = format!("/people/{}", ada.id);
    let mut answers = Vec::new();
    for what in READS {
        answers.push(get(app, program, &format!("{person}/{what}?{}", days())).await);
    }
    answers.push(get(app, program, &format!("{person}/pictures/{}/{}", picture.0, picture.1)).await);
    answers.push(get(app, program, claim).await);
    for external in ["old", "new"] {
        let body = json!({ "user": "ada", "projects": ["game"], "start": date(ago(10.0)), "end": date(ago(2.0)),
                           "external_ref": external });
        answers.push(post(app, program, "/claims", body).await);
    }
    for res in &answers {
        refused(res, StatusCode::FORBIDDEN, "not_allowed");
        assert!(res.json()["error"].as_str().unwrap().contains("review scope"), "{}", res.body);
    }
    let found = post(app, program, "/people/lookup", json!({ "id": ada.id })).await;
    assert_eq!(found.json()["record_open"], json!(false), "{}", found.body);
    assert_eq!(ada.read("/api/app/apps").await[0]["record_open"], json!(false));
    assert_eq!(ada.read("/settings/export").await["connected_apps"].as_array().unwrap().last().unwrap()["record_open"], json!(false));
}

#[tokio::test]
async fn an_approval_from_before_opens_nothing_until_approved_again() {
    let folder = Folder(std::env::temp_dir().join(format!("parallax-program-terms-{}-{}", std::process::id(), now() as u64)));
    let app = TestApp::with(&[("PARALLAX_PROOF_DIR", folder.0.to_str().unwrap()), KEY]).await;
    let mut ada = review::person(&app, "Ada").await;
    let one = review::program(&app, "one").await;
    let at = worked(&app, &ada).await;
    let shown = picture(&app, &ada, at + 60.0, Some(Some(json!({ "terms": 1 })))).await;
    let person = format!("/people/{}", ada.id);
    let time = format!("{person}/time?{}", days());

    // A form without the field, as from a page opened before this version, opens nothing.
    consent(&app, &mut ada, &one, "review", false).await;
    refused(&get(&app, &one, &time).await, StatusCode::FORBIDDEN, "not_allowed");
    allow(&app, &mut ada, &one, "review").await;
    let body = json!({ "user": "ada", "projects": ["game"], "start": date(ago(10.0)), "end": date(ago(2.0)), "external_ref": "old" });
    let res = post(&app, &one, "/claims", body).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let claim = format!("/claims/{}", res.json()["id"]);

    // A live connection with `review` from before.
    app.exec("UPDATE app_grants SET review_terms = 0").await;
    closed(&app, &mut ada, &one, &claim, shown).await;
    // Connecting again with a page that did not show the sentence leaves it so.
    consent(&app, &mut ada, &one, "profile", false).await;
    closed(&app, &mut ada, &one, &claim, shown).await;

    allow(&app, &mut ada, &one, "review").await;
    read(&app, &one, &time).await;
    read(&app, &one, &claim).await;
    assert_eq!(get(&app, &one, &format!("{person}/pictures/{}/{}", shown.0, shown.1)).await.status, StatusCode::OK);

    // Connecting again for something else never takes the approval away.
    consent(&app, &mut ada, &one, "profile", false).await;
    read(&app, &one, &time).await;
    assert_eq!(ada.read("/api/app/apps").await[0]["record_open"], json!(true));

    disconnect_all(&mut ada).await;
    for path in [&time, &claim] {
        refused(&get(&app, &one, path).await, StatusCode::NOT_FOUND, "not_found");
    }
    // Nothing comes back with a connection made after that.
    consent(&app, &mut ada, &one, "review", false).await;
    refused(&get(&app, &one, &time).await, StatusCode::FORBIDDEN, "not_allowed");
    app.finish().await;
}

/// Only a verified program asks for `review`, reads records and freezes claims, and that is looked at on every request.
#[tokio::test]
async fn taking_verification_away_closes_the_record_at_once_and_nothing_else() {
    let folder = Folder(std::env::temp_dir().join(format!("parallax-program-verified-{}-{}", std::process::id(), now() as u64)));
    let app = TestApp::with(&[("PARALLAX_PROOF_DIR", folder.0.to_str().unwrap()), KEY]).await;
    let mut ada = review::person(&app, "Ada").await;
    let one = review::program(&app, "one").await;
    let at = worked(&app, &ada).await;
    let shown = picture(&app, &ada, at + 60.0, Some(Some(json!({ "terms": 1 })))).await;
    let person = format!("/people/{}", ada.id);
    let claim_body = |r: &str| json!({ "user": "ada", "projects": ["game"], "start": date(ago(10.0)), "end": date(ago(2.0)), "external_ref": r });
    allow(&app, &mut ada, &one, "read+review").await;
    let claim = format!("/claims/{}", post(&app, &one, "/claims", claim_body("old")).await.json()["id"]);
    read(&app, &one, &claim).await;
    assert_eq!(read(&app, &one, "/key").await["reads"].as_array().unwrap().len(), 6);

    programs::set_verified(&app.st.pool, None, "one", false, "test").await.unwrap();
    let mut answers = vec![
        get(&app, &one, &format!("{person}/pictures/{}/{}", shown.0, shown.1)).await,
        get(&app, &one, &claim).await,
        post(&app, &one, "/claims", claim_body("old")).await,
        post(&app, &one, "/claims", claim_body("new")).await,
        post(&app, &one, "/people/lookup", json!({ "id": ada.id })).await,
    ];
    for what in READS {
        answers.push(get(&app, &one, &format!("{person}/{what}?{}", days())).await);
    }
    for res in &answers {
        refused(res, StatusCode::FORBIDDEN, "not_verified");
    }
    let key = read(&app, &one, "/key").await;
    assert_eq!((&key["program"]["verified"], &key["reads"]), (&json!(false), &json!([])));
    assert_eq!(ada.read("/api/app/apps").await[0]["record_open"], json!(false));
    assert_eq!(ada.read("/settings/export").await["connected_apps"][0]["record_open"], json!(false));
    // What every program reads goes on.
    assert_eq!(review::api(&app, &one, "/api/v1/users/ada/stats", None).await.status, StatusCode::OK);

    // No approval for it is shown or taken, and a page for something else doesn't bring it up.
    let link = |scope: &str| {
        format!("/oauth/authorize?response_type=code&client_id=one&redirect_uri=https://hours.example.com/callback&scope={scope}")
    };
    for scope in ["review", "profile+review"] {
        let page = ada.get(&link(scope)).await;
        assert_eq!(page.status, StatusCode::FORBIDDEN, "{}", page.body);
        assert!(page.body.contains("Only verified programs can request the review scope."), "{}", page.body);
        assert!(!page.body.contains("Your whole record"), "{}", page.body);
    }
    let csrf = ada.browser.csrf().await;
    let forced = [
        ("csrf", csrf.as_str()), ("client_id", "one"), ("redirect_uri", "https://hours.example.com/callback"),
        ("response_type", "code"), ("scope", "review"), ("review_terms", "1"), ("decision", "authorize"),
    ];
    assert_eq!(ada.browser.post("/oauth/authorize", &forced).await.status, StatusCode::FORBIDDEN);
    let page = ada.get(&link("profile+read")).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(!page.body.contains("review_terms"), "{}", page.body);
    allow(&app, &mut ada, &one, "profile+read").await;
    refused(&get(&app, &one, &claim).await, StatusCode::FORBIDDEN, "not_verified");

    // Verified again, what the person approved opens again.
    programs::set_verified(&app.st.pool, None, "one", true, "test").await.unwrap();
    read(&app, &one, &claim).await;
    read(&app, &one, &format!("{person}/time?{}", days())).await;
    app.finish().await;
}

/// A connection made before the migration that added `review_terms` has the value that opens nothing.
#[tokio::test]
async fn a_connection_from_before_the_migration_has_no_approval_of_the_record() {
    let app = TestApp::new().await;
    let c = app.st.pool.get().await.unwrap();
    let schema: String = c.query_one("SELECT current_schema()", &[]).await.unwrap().get(0);
    let mut before = format!(
        "DROP SCHEMA {schema} CASCADE; CREATE SCHEMA {schema};
         CREATE TABLE schema_migrations (version INT PRIMARY KEY, name TEXT NOT NULL, applied_at TIMESTAMPTZ NOT NULL DEFAULT now());"
    );
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    for (path, version) in files.iter().zip(1..=29) {
        before += &std::fs::read_to_string(path).unwrap();
        before += &format!(";\nINSERT INTO schema_migrations (version, name) VALUES ({version}, 'before');\n");
    }
    before += "INSERT INTO users (hca_sub, username) VALUES ('sub', 'ada');
        INSERT INTO programs (slug, name) VALUES ('one', 'ONE');
        INSERT INTO app_grants (user_id, program_id, redirect_uri, expires_at, code_hash, code_challenge, code_expires_at, scopes)
        SELECT u.id, p.id, 'https://hours.example.com/callback', now() + interval '1 day', 'code', '', now(), '{review}'
        FROM users u, programs p;";
    c.batch_execute(&before).await.unwrap();
    db::migrate(&app.st.pool).await.unwrap();
    let terms: i32 = c.query_one("SELECT review_terms FROM app_grants", &[]).await.unwrap().get(0);
    assert_eq!(terms, 0);
    drop(c);
    app.finish().await;
}

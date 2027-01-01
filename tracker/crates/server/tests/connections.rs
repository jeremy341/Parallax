mod common;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use base64::Engine;
use common::{form, query_of, user_id, Browser, Resp, TestApp};
use parallax_core::pkce;
use parallax_server::util::urlenc;
use parallax_server::{connections, jobs, programs};
use serde_json::{json, Value};

const BACK: &str = "https://hours.example.com/parallax/callback";
const STATE: &str = "state-0123456789abcdef";
const VERIFIER: &str = "verifier-0123456789-0123456789-0123456789-abc";

/// A program staff let people connect to.
async fn register(app: &TestApp, slug: &str, name: &str, address: &str) {
    programs::create(&app.st.pool, None, slug, name, "test").await.unwrap();
    connections::set_addresses(&app.st.pool, None, slug, &[address.to_string()], "test").await.unwrap();
}

/// 2026-05-01, 2026-06-01 and 2026-06-02, midnight UTC.
const MAY: i64 = 1_777_593_600;
const JUNE: i64 = 1_780_272_000;

async fn seed(app: &TestApp, user: i64) {
    let day = JUNE + 86_400;
    let spans: Vec<String> = [
        (MAY, 100, "'ada/game'", "editing"),
        (JUNE, 3600, "'ada/game'", "editing"),
        (JUNE + 4000, 600, "'ada/game'", "testing"),
        (day, 60, "'ada/game'", "terminal"),
        (day + 100, 7200, "'ada/diary'", "editing"),
        (day + 8000, 500, "'ada/secret'", "editing"),
        (day + 9000, 40, "NULL", "editing"),
    ]
    .iter()
    .map(|(at, secs, project, class)| {
        format!("SELECT id, user_id, {at}, {}, {project}, '{class}', 'v11' FROM devices WHERE user_id = {user}", at + secs)
    })
    .collect();
    app.exec(&format!(
        "INSERT INTO projects (user_id, id, first_seen, last_seen) VALUES
            ({user}, 'ada/game', 1, 3), ({user}, 'ada/diary', 1, 2), ({user}, 'ada/secret', 1, 1);
         UPDATE projects SET hidden = TRUE WHERE user_id = {user} AND id = 'ada/secret';
         INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule) {};
         INSERT INTO agent_spans (device_id, user_id, start_ts, end_ts, project)
         SELECT id, user_id, {day}, {} , 'ada/game' FROM devices WHERE user_id = {user};",
        spans.join(" UNION ALL "),
        day + 9000,
    ))
    .await;
}

/// Ada, signed in, with two projects and a hidden one, and Stardance registered.
async fn setup(app: &TestApp) -> Browser<'_> {
    register(app, "stardance", "Stardance", BACK).await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
    ada.pair("laptop").await;
    seed(app, user_id(app, "ada").await).await;
    ada
}

fn link(client: &str, back: &str) -> String {
    format!(
        "/oauth/authorize?response_type=code&client_id={client}&redirect_uri={}&state={STATE}&code_challenge={}&code_challenge_method=S256&scope=read",
        urlenc(back),
        pkce::challenge(VERIFIER)
    )
}

/// The consent page's form, as a browser would send it, with `changes` in place of its own values.
fn answer<'a>(csrf: &'a str, challenge: &'a str, decision: &'a str, changes: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut pairs = vec![
        ("csrf", csrf),
        ("client_id", "stardance"),
        ("redirect_uri", BACK),
        ("response_type", "code"),
        ("state", STATE),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        ("scope", "read"),
        ("decision", decision),
    ];
    for (key, value) in changes {
        pairs.iter_mut().find(|p| p.0 == *key).expect("a field of the form").1 = value;
    }
    pairs
}

async fn submit(b: &mut Browser<'_>, decision: &str) -> Resp {
    // Not from the consent page, which a connected app no longer gets.
    let csrf = b.csrf().await;
    let challenge = pkce::challenge(VERIFIER);
    b.post("/oauth/authorize", &answer(&csrf, &challenge, decision, &[])).await
}

/// Where the page after an answer sends the browser.
fn sent_to(res: &Resp) -> String {
    let at = res.body.find("content=\"0;url=").expect("a page that moves on") + "content=\"0;url=".len();
    res.body[at..].split('"').next().unwrap().replace("&#38;", "&").replace("&amp;", "&")
}

async fn allow(b: &mut Browser<'_>) -> String {
    let res = submit(b, "authorize").await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let to = sent_to(&res);
    assert!(to.starts_with(&format!("{BACK}?")), "{to}");
    let q = query_of(&to);
    assert_eq!(q["state"], STATE);
    q["code"].clone()
}

async fn exchange_with(app: &TestApp, code: &str, verifier: &str, client: &str, back: &str) -> Resp {
    let body = form(&[
        ("grant_type", "authorization_code"),
        ("code", code),
        ("client_id", client),
        ("redirect_uri", back),
        ("code_verifier", verifier),
    ]);
    app.send(
        Request::post("/oauth/token")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(body))
            .unwrap(),
    )
    .await
}

async fn exchange(app: &TestApp, code: &str) -> Resp {
    exchange_with(app, code, VERIFIER, "stardance", BACK).await
}

async fn connected(app: &TestApp, b: &mut Browser<'_>) -> String {
    let code = allow(b).await;
    let res = exchange(app, &code).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    res.json()["access_token"].as_str().unwrap().to_owned()
}

async fn hours(app: &TestApp, token: &str) -> Resp {
    app.api(Method::GET, "/api/v1/authenticated/hours?start_date=2026-05-01&end_date=2026-06-02", None, Some(token)).await
}

async fn revoke(app: &TestApp, token: &str, client: &str) -> Resp {
    let body = form(&[("token", token), ("client_id", client)]);
    app.send(
        Request::post("/oauth/revoke")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(body))
            .unwrap(),
    )
    .await
}

async fn post_json(b: &Browser<'_>, endpoint: &str, body: Value, origin: &str) -> Resp {
    let cookie = b.jar.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
    b.app
        .send(
            Request::post(endpoint)
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, cookie)
                .header(header::ORIGIN, origin)
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
}

async fn csrf_of(b: &mut Browser<'_>) -> String {
    b.get("/api/app/me").await.json()["csrf"].as_str().unwrap().to_owned()
}

async fn live_grants(app: &TestApp) -> i64 {
    let c = app.st.pool.get().await.unwrap();
    c.query_one("SELECT count(*) FROM app_grants WHERE revoked_at IS NULL", &[]).await.unwrap().get(0)
}

async fn all_grants(app: &TestApp) -> i64 {
    let c = app.st.pool.get().await.unwrap();
    c.query_one("SELECT count(*) FROM app_grants", &[]).await.unwrap().get(0)
}

async fn actions(app: &TestApp) -> Vec<String> {
    let c = app.st.pool.get().await.unwrap();
    c.query("SELECT action FROM audit_log WHERE action LIKE 'app.%' ORDER BY id", &[])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

#[tokio::test]
async fn an_app_reads_what_the_page_said_and_every_step_is_logged() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;

    let page = ada.get(&link("stardance", BACK)).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert_eq!(page.headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(page.headers[header::X_FRAME_OPTIONS], "DENY", "the page can't be framed and clicked through");
    assert!(page.headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap().contains("frame-ancestors 'none'"));
    assert!(page.body.contains("Stardance wants to connect"), "{}", page.body);
    assert!(page.body.contains("hours.example.com"), "it says where the hours go");
    assert!(page.body.contains("Every stretch of counted time with its start and end"));
    assert!(!page.body.contains("Your profile") && !page.body.contains("Review of your work"), "only what is asked");
    assert!(page.body.contains("Not verified by Parallax. Only continue if you know this program."));
    assert!(page.body.contains(">Authorize</button>") && page.body.contains(">Cancel</button>"));
    assert_eq!(all_grants(&app).await, 0, "looking at the page allows nothing");

    let code = allow(&mut ada).await;
    let c = app.st.pool.get().await.unwrap();
    let stored: i64 = c.query_one("SELECT count(*) FROM app_grants WHERE code_hash = $1", &[&code]).await.unwrap().get(0);
    assert_eq!(stored, 0, "the code is stored hashed");
    drop(c);

    let res = exchange(&app, &code).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.headers[header::CACHE_CONTROL], "no-store");
    let body = res.json();
    let token = body["access_token"].as_str().unwrap().to_owned();
    assert!(token.starts_with("app_"));
    assert_eq!(body["token_type"], "Bearer");
    assert_eq!(body["scope"], "read");
    assert_eq!(body["expires_in"], 504_911_232, "what Hackatime says");

    let read = hours(&app, &token).await;
    assert_eq!(read.status, StatusCode::OK, "{}", read.body);
    assert_eq!(read.headers[header::CACHE_CONTROL], "no-store");
    // Agent runtime is not counted time. The hidden project (500 s) and time with no project (40 s) are in the total.
    assert_eq!(
        read.json(),
        json!({ "start_date": "2026-05-01", "end_date": "2026-06-02", "total_seconds": 100 + 3600 + 600 + 60 + 7200 + 500 + 40 })
    );
    let projects = app.api(Method::GET, "/api/v1/authenticated/projects", None, Some(&token)).await.json();
    let listed: Vec<(&str, i64)> = projects["projects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["name"].as_str().unwrap(), p["total_seconds"].as_i64().unwrap()))
        .collect();
    assert_eq!(listed, [("ada/diary", 7200), ("ada/game", 4360)], "a hidden project is not named");
    assert!(projects["projects"][0]["archived"] == false && projects["projects"][0]["most_recent_heartbeat"].is_string());
    let streak = app.api(Method::GET, "/api/v1/authenticated/streak", None, Some(&token)).await;
    assert!(streak.json()["streak_days"].is_i64(), "{}", streak.body);
    let me = app.api(Method::GET, "/api/v1/authenticated/me", None, Some(&token)).await;
    assert_eq!((me.status, me.json()["error"].as_str()), (StatusCode::FORBIDDEN, Some("insufficient_scope")));
    hours(&app, &token).await;

    let listed = ada.get("/api/app/apps").await;
    assert_eq!(listed.status, StatusCode::OK);
    let listed = listed.json();
    assert_eq!(listed[0]["app"], "Stardance");
    assert_eq!(listed[0]["host"], "hours.example.com");
    assert_eq!((listed[0]["scopes"].clone(), listed[0]["verified"].clone()), (json!(["read"]), json!(false)));
    assert!(listed[0]["last_read_at"].is_string());
    assert!(!listed.to_string().contains(&token) && !listed.to_string().contains("hash"));

    assert_eq!(actions(&app).await, ["app.connect", "app.token", "app.read"], "reads are logged once an hour");
    let log = ada.get("/api/app/activity").await.json();
    let lines: Vec<&str> = log["items"].as_array().unwrap().iter().map(|i| i["summary"].as_str().unwrap()).collect();
    assert_eq!(lines, ["Stardance read your hours", "Stardance finished connecting", "You authorized Stardance to read your hours"]);
    let c = app.st.pool.get().await.unwrap();
    let leaked: i64 = c
        .query_one("SELECT count(*) FROM audit_log WHERE detail::text LIKE '%' || $1 || '%' OR detail::text LIKE '%' || $2 || '%'", &[&token, &code])
        .await
        .unwrap()
        .get(0);
    assert_eq!(leaked, 0, "neither code nor token is logged");
    drop(c);

    let export = ada.get("/settings/export").await;
    assert!(export.body.contains("connected_apps") && export.body.contains("Stardance"), "{}", export.body);
    assert!(!export.body.contains(&token));
    app.finish().await;
}

#[tokio::test]
async fn a_link_that_does_not_match_exactly_goes_nowhere() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    register(&app, "other", "Other", "https://other.example.com/cb").await;
    let good = link("stardance", BACK);
    let challenge = pkce::challenge(VERIFIER);
    let bad = [
        link("stardance", "https://evil.example.com/cb"),
        link("stardance", &format!("{BACK}/")),
        link("stardance", &format!("{BACK}?next=https://evil.example.com")),
        link("stardance", &format!("{BACK}/../evil")),
        link("stardance", "https://hours.example.com.evil.example.com/parallax/callback"),
        link("stardance", "http://hours.example.com/parallax/callback"),
        link("stardance", "https://HOURS.example.com/parallax/callback"),
        // Another program's address.
        link("stardance", "https://other.example.com/cb"),
        link("nobody", BACK),
        good.replace("response_type=code", "response_type=token"),
        good.replace(STATE, "two%20words"),
        good.replace(STATE, &"s".repeat(1025)),
        good.replace("code_challenge_method=S256", "code_challenge_method=plain"),
        good.replace(&format!("&code_challenge={challenge}"), ""),
        good.replace("scope=read", "scope=write"),
        "/oauth/authorize".to_string(),
    ];
    for path in &bad {
        // Signed in or not, nothing leaves the site.
        let signed_out = app.browser().get(path).await;
        for res in [ada.get(path).await, signed_out] {
            assert_eq!(res.status, StatusCode::BAD_REQUEST, "{path}");
            assert!(res.headers.get(header::LOCATION).is_none(), "{path}");
            assert!(res.body.contains("connect link doesn") && !res.body.contains("http-equiv=\"refresh\""), "{path}");
            assert!(!res.body.contains("evil.example.com"), "nothing from the link is echoed");
        }
    }
    let duplicated = format!("{good}&redirect_uri={}", urlenc("https://evil.example.com/cb"));
    assert_eq!(ada.get(&duplicated).await.status, StatusCode::BAD_REQUEST, "two addresses are refused");

    // The form is checked again: changing the address there goes nowhere either.
    let csrf = ada.get(&good).await.csrf();
    let res = ada.post("/oauth/authorize", &answer(&csrf, &challenge, "authorize", &[("redirect_uri", "https://evil.example.com/cb")])).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert!(!res.body.contains("http-equiv=\"refresh\""));
    assert_eq!(all_grants(&app).await, 0);
    app.finish().await;
}

#[tokio::test]
async fn signing_in_brings_you_back_to_the_question_not_past_it() {
    let app = TestApp::new().await;
    register(&app, "stardance", "Stardance", BACK).await;
    let mut b = app.browser();
    b.sign_in("Ada", "ada@example.test").await;
    b.jar.clear();

    let path = link("stardance", BACK);
    let res = b.get(&path).await;
    assert_eq!(res.status, StatusCode::SEE_OTHER);
    let login = res.location();
    assert!(login.starts_with("/auth/login?next="), "{login}");
    let next = query_of(&format!("http://x{login}"))["next"].clone();
    assert!(next.starts_with("/oauth/authorize?") && next.contains(STATE), "{next}");

    // The whole sign-in, then the address it returns to.
    let to_provider = b.get(&login).await.location();
    let q = query_of(&to_provider);
    let mut pairs: Vec<(&str, &str)> = q.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    pairs.extend([
        ("action", "approve"),
        ("name", "Ada"),
        ("email", "ada@example.test"),
        ("slack_id", "U0TEST"),
        ("verification_status", "verified"),
        ("ysws_eligible", "on"),
    ]);
    let callback = b.post("/mock-auth/oauth/authorize", &pairs).await.location();
    let back = b.get(&callback).await;
    assert_eq!(back.location(), next, "sign-in returns to the consent page, not the dashboard");
    let page = b.get(&next).await;
    assert!(page.body.contains("Stardance wants to connect"), "{}", page.body);
    assert_eq!(all_grants(&app).await, 0);
    app.finish().await;
}

#[tokio::test]
async fn nothing_is_allowed_without_the_persons_own_answer() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    let mut eve = app.browser();
    eve.sign_in("Eve", "eve@example.test").await;
    let challenge = pkce::challenge(VERIFIER);
    let good_csrf = ada.get(&link("stardance", BACK)).await.csrf();
    let eve_csrf = eve.get(&link("stardance", BACK)).await.csrf();

    for csrf in ["", "nonsense", &eve_csrf] {
        let res = ada.post("/oauth/authorize", &answer(csrf, &challenge, "authorize", &[])).await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{csrf}");
    }
    let body = form(&answer(&good_csrf, &challenge, "authorize", &[]));
    for origin in [None, Some("https://evil.example.com")] {
        let res = ada.request(Method::POST, "/oauth/authorize", Some(body.clone()), origin).await;
        assert_eq!(res.status, StatusCode::FORBIDDEN);
    }
    let anon = app.browser().post("/oauth/authorize", &answer(&good_csrf, &challenge, "authorize", &[])).await;
    assert_eq!(anon.status, StatusCode::UNAUTHORIZED);
    let odd = ada.post("/oauth/authorize", &answer(&good_csrf, &challenge, "maybe", &[])).await;
    assert_eq!(odd.status, StatusCode::BAD_REQUEST);
    assert_eq!(all_grants(&app).await, 0);

    let denied = ada.post("/oauth/authorize", &answer(&good_csrf, &challenge, "deny", &[])).await;
    assert_eq!(denied.status, StatusCode::OK, "{}", denied.body);
    let q = query_of(&sent_to(&denied));
    assert_eq!((q["error"].as_str(), q["state"].as_str()), ("access_denied", STATE));
    assert_eq!(q["error_description"], "The resource owner or authorization server denied the request.");
    assert!(!q.contains_key("code"));
    assert_eq!(all_grants(&app).await, 0);
    assert_eq!(actions(&app).await, ["app.deny"]);

    app.finish().await;
}

#[tokio::test]
async fn a_code_works_once_for_the_app_that_asked_and_not_for_long() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    register(&app, "other", "Other", "https://other.example.com/cb").await;
    let wrong_verifier = "wrong-0123456789-0123456789-0123456789-abcdef";

    // Wrong verifier, app or address: refused, and the code is spent.
    for (verifier, client, back) in [
        (wrong_verifier, "stardance", BACK),
        (VERIFIER, "other", BACK),
        (VERIFIER, "stardance", "https://other.example.com/cb"),
    ] {
        let code = allow(&mut ada).await;
        let res = exchange_with(&app, &code, verifier, client, back).await;
        assert_eq!((res.status, res.json()["error"].as_str()), (StatusCode::BAD_REQUEST, Some("invalid_grant")));
        assert_eq!(exchange(&app, &code).await.status, StatusCode::BAD_REQUEST, "no second try");
        assert_eq!(live_grants(&app).await, 0);
    }

    let code = allow(&mut ada).await;
    app.exec("UPDATE app_grants SET code_expires_at = now() - interval '1 second' WHERE revoked_at IS NULL").await;
    assert_eq!(exchange(&app, &code).await.status, StatusCode::BAD_REQUEST, "too late");
    assert_eq!(exchange(&app, "apc_made-up").await.status, StatusCode::BAD_REQUEST);
    let other_grant = app
        .send(
            Request::post("/oauth/token")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("grant_type=client_credentials&client_id=stardance"))
                .unwrap(),
        )
        .await;
    assert_eq!(other_grant.json()["error"], "unsupported_grant_type");

    let code = allow(&mut ada).await;
    let token = exchange(&app, &code).await.json()["access_token"].as_str().unwrap().to_owned();
    assert_eq!(hours(&app, &token).await.status, StatusCode::OK);
    // Someone with the code but not the verifier can't end the connection.
    assert_eq!(exchange_with(&app, &code, wrong_verifier, "stardance", BACK).await.status, StatusCode::BAD_REQUEST);
    assert_eq!(hours(&app, &token).await.status, StatusCode::OK);
    // The same code and verifier again means two parties hold them.
    assert_eq!(exchange(&app, &code).await.status, StatusCode::BAD_REQUEST);
    assert_eq!(hours(&app, &token).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(actions(&app).await.last().unwrap(), "app.replay");
    app.finish().await;
}

#[tokio::test]
async fn an_app_token_opens_one_door() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    app.exec("UPDATE users SET is_public = FALSE").await;
    let token = connected(&app, &mut ada).await;

    for path in ["/api/v1/users/my/stats", "/api/v1/users/ada/stats", "/api/v1/users/ada/projects"] {
        let res = app.api(Method::GET, path, None, Some(&token)).await;
        assert_eq!(res.status, StatusCode::OK, "read allows the person's own reads: {path} {}", res.body);
        assert!(!res.body.contains("ada/secret"), "{path}: {}", res.body);
    }
    for path in [
        "/api/v1/users/eve/stats",
        "/api/v1/users/ada/spans",
        "/api/v1/device/me",
        "/api/app/me",
        "/api/app/dashboard",
        "/api/app/apps",
    ] {
        let res = app.api(Method::GET, path, None, Some(&token)).await;
        let refused = [StatusCode::UNAUTHORIZED, StatusCode::NOT_FOUND, StatusCode::FORBIDDEN];
        assert!(refused.contains(&res.status), "{path} {}: {}", res.status, res.body);
    }
    for method in [Method::POST, Method::PUT, Method::DELETE] {
        let res = app.api(method.clone(), "/api/v1/authenticated/hours", None, Some(&token)).await;
        assert_eq!(res.status, StatusCode::METHOD_NOT_ALLOWED, "{method}");
    }
    assert_eq!(common::upload(&app, &token, Vec::new()).await.status, StatusCode::UNAUTHORIZED);
    // Never from the address bar, where it would be logged.
    let in_url = app.api(Method::GET, &format!("/api/v1/authenticated/hours?access_token={token}&api_key={token}"), None, None).await;
    assert_eq!(in_url.status, StatusCode::UNAUTHORIZED);
    for other in ["app_nope", "pat_nope", "kp_nope"] {
        assert_eq!(hours(&app, other).await.status, StatusCode::UNAUTHORIZED);
    }

    // The app can revoke its own token. A token that means nothing gets the same answer and changes nothing; another
    // app's name is refused.
    let res = revoke(&app, "app_nope", "stardance").await;
    assert_eq!((res.status, res.json()), (StatusCode::OK, json!({})));
    let res = revoke(&app, &token, "other").await;
    assert_eq!((res.status, res.json()["error"].as_str()), (StatusCode::FORBIDDEN, Some("unauthorized_client")));
    assert_eq!(hours(&app, &token).await.status, StatusCode::OK);
    assert_eq!(revoke(&app, &token, "stardance").await.status, StatusCode::OK);
    assert_eq!(hours(&app, &token).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(actions(&app).await.last().unwrap(), "app.disconnect_app");
    app.finish().await;
}

#[tokio::test]
async fn removing_an_app_stops_the_very_next_read() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    let mut eve = app.browser();
    eve.sign_in("Eve", "eve@example.test").await;
    let token = connected(&app, &mut ada).await;
    let id = ada.get("/api/app/apps").await.json()[0]["id"].as_i64().unwrap();
    assert_eq!(eve.get("/api/app/apps").await.json(), json!([]));

    let eve_csrf = csrf_of(&mut eve).await;
    let res = post_json(&eve, "/api/app/apps/disconnect", json!({ "id": id, "csrf": eve_csrf }), &app.url).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "not hers");
    let csrf = csrf_of(&mut ada).await;
    let res = post_json(&ada, "/api/app/apps/disconnect", json!({ "id": id, "csrf": eve_csrf }), &app.url).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = post_json(&ada, "/api/app/apps/disconnect", json!({ "id": id, "csrf": csrf }), "https://evil.example.com").await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(hours(&app, &token).await.status, StatusCode::OK);

    let res = post_json(&ada, "/api/app/apps/disconnect", json!({ "id": id, "csrf": csrf }), &app.url).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let after = hours(&app, &token).await;
    assert_eq!((after.status, after.json()["error"].as_str()), (StatusCode::UNAUTHORIZED, Some("invalid_token")));
    assert_eq!(ada.get("/api/app/apps").await.json(), json!([]));
    assert_eq!(actions(&app).await.last().unwrap(), "app.disconnect");

    // Connecting again gives a new token and never wakes the old one.
    let first = token;
    let second = connected(&app, &mut ada).await;
    let third = connected(&app, &mut ada).await;
    assert_eq!(hours(&app, &first).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(hours(&app, &second).await.status, StatusCode::OK, "signing in again ends nothing");
    assert_eq!(hours(&app, &third).await.status, StatusCode::OK);
    assert_eq!(live_grants(&app).await, 1);
    app.finish().await;
}

#[tokio::test]
async fn access_ends_on_time_and_with_a_ban_or_a_removed_address() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    let token = connected(&app, &mut ada).await;

    app.exec("UPDATE users SET trust = 'banned'").await;
    assert_eq!(hours(&app, &token).await.status, StatusCode::UNAUTHORIZED);
    app.exec("UPDATE users SET trust = 'unscored'").await;
    app.exec("UPDATE app_grants SET expires_at = now() + interval '1 day'").await;
    assert_eq!(hours(&app, &token).await.status, StatusCode::OK);
    let c = app.st.pool.get().await.unwrap();
    let renewed: bool = c.query_one("SELECT expires_at > now() + interval '89 days' FROM app_grants", &[]).await.unwrap().get(0);
    assert!(renewed, "a read gives another 90 days");
    drop(c);

    app.exec("UPDATE app_grants SET expires_at = now() - interval '1 second'").await;
    assert_eq!(hours(&app, &token).await.status, StatusCode::UNAUTHORIZED, "before any cleanup runs");
    assert_eq!(ada.get("/api/app/apps").await.json(), json!([]));
    jobs::cleanup(&app.st).await.unwrap();
    assert_eq!(actions(&app).await.last().unwrap(), "app.expire");
    assert_eq!(live_grants(&app).await, 0);

    let token = connected(&app, &mut ada).await;
    let moved = "https://new.example.com/cb".to_string();
    let cut = connections::set_addresses(&app.st.pool, None, "stardance", &[moved.clone()], "test").await.unwrap();
    assert_eq!(cut, 1);
    assert_eq!(hours(&app, &token).await.status, StatusCode::UNAUTHORIZED);
    connections::set_addresses(&app.st.pool, None, "stardance", &[BACK.to_string(), moved], "test").await.unwrap();
    assert_eq!(hours(&app, &token).await.status, StatusCode::UNAUTHORIZED, "putting the address back revives nothing");
    assert!(actions(&app).await.contains(&"app.disconnect_staff".to_string()));
    app.finish().await;
}

#[tokio::test]
async fn only_admins_say_where_a_program_may_send_people() {
    let app = TestApp::new().await;
    let mut boss = app.browser();
    boss.sign_in("Boss", "boss@example.test").await;
    programs::create(&app.st.pool, None, "stardance", "Stardance", "test").await.unwrap();
    assert_eq!(app.browser().get(&link("stardance", BACK)).await.status, StatusCode::BAD_REQUEST, "off until set");

    let csrf = boss.csrf().await;
    let save = [("csrf", csrf.as_str()), ("slug", "stardance"), ("addresses", BACK)];
    assert_eq!(boss.post("/admin/programs/connect", &save).await.status, StatusCode::NOT_FOUND);
    app.exec("UPDATE users SET role = 'reviewer'").await;
    assert_eq!(boss.post("/admin/programs/connect", &save).await.status, StatusCode::NOT_FOUND);
    app.exec("UPDATE users SET role = 'admin'").await;
    let no_csrf = [("csrf", ""), ("slug", "stardance"), ("addresses", BACK)];
    assert_eq!(boss.post("/admin/programs/connect", &no_csrf).await.status, StatusCode::FORBIDDEN);
    let saved = boss.post("/admin/programs/connect", &save).await;
    assert_eq!(saved.status, StatusCode::SEE_OTHER, "{}", saved.body);
    let admin = boss.get("/admin").await;
    assert!(admin.body.contains(BACK), "{}", admin.body);

    for bad in [
        "http://example.com/cb",
        "https://127.0.0.1/cb",
        "https://localhost/cb",
        "https://[::1]/cb",
        "https://user:pass@example.com/cb",
        "https://example.com:8443/cb",
        "https://example.com/cb?x=1",
        "https://example.com/cb#frag",
        "https://example.com",
        "https://EXAMPLE.com/cb",
        "https://example.com/a/../cb",
        "javascript:alert(1)",
        "parallax://cb",
    ] {
        let res = connections::set_addresses(&app.st.pool, None, "stardance", &[bad.to_string()], "test").await;
        assert!(res.is_err(), "{bad}");
    }
    let many: Vec<String> = (0..6).map(|i| format!("https://example.com/{i}")).collect();
    assert!(connections::set_addresses(&app.st.pool, None, "stardance", &many, "test").await.is_err());
    assert_eq!(app.browser().get(&link("stardance", BACK)).await.status, StatusCode::SEE_OTHER, "nothing bad was saved");
    for good in ["http://localhost:3000/cb", "http://127.0.0.1:8/cb", "http://[::1]:9000/cb"] {
        connections::set_addresses(&app.st.pool, None, "stardance", &[good.to_string()], "test").await.unwrap();
    }
    for bad in ["http://localhost:3000/cb?x=1", "http://localhost:3000/cb#f", "http://a@localhost/cb", "http://10.0.0.1/cb"] {
        assert!(connections::set_addresses(&app.st.pool, None, "stardance", &[bad.to_string()], "test").await.is_err(), "{bad}");
    }

    // Empty turns it off.
    let off = [("csrf", csrf.as_str()), ("slug", "stardance"), ("addresses", "")];
    assert_eq!(boss.post("/admin/programs/connect", &off).await.status, StatusCode::SEE_OTHER);
    assert_eq!(app.browser().get(&link("stardance", BACK)).await.status, StatusCode::BAD_REQUEST);
    app.finish().await;
}

#[tokio::test]
async fn reads_and_guesses_are_rate_limited() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    let token = connected(&app, &mut ada).await;
    app.st.limits.stop_clock();
    let mut limited = None;
    for n in 0..310 {
        let res = hours(&app, &token).await;
        if res.status == StatusCode::TOO_MANY_REQUESTS {
            assert!(res.headers.contains_key(header::RETRY_AFTER));
            limited = Some(n);
            break;
        }
        assert_eq!(res.status, StatusCode::OK);
    }
    assert_eq!(limited, Some(300), "a burst of 300 per connection");

    let mut guessed = false;
    for _ in 0..20 {
        guessed |= hours(&app, "app_guess").await.status == StatusCode::TOO_MANY_REQUESTS;
    }
    assert!(guessed, "bad tokens are limited by address");

    let mut traded = false;
    for _ in 0..130 {
        traded |= exchange(&app, "apc_guess").await.status == StatusCode::TOO_MANY_REQUESTS;
    }
    assert!(traded, "code guesses are limited by address");

    let mut looked = false;
    for _ in 0..40 {
        looked |= ada.get(&link("stardance", BACK)).await.status == StatusCode::TOO_MANY_REQUESTS;
    }
    assert!(looked, "the consent page is limited by person");
    app.finish().await;
}

async fn token_post(app: &TestApp, content: &str, basic: Option<(&str, &str)>, body: String) -> Resp {
    let mut req = Request::post("/oauth/token").header(header::CONTENT_TYPE, content);
    if let Some((id, secret)) = basic {
        let raw = base64::engine::general_purpose::STANDARD.encode(format!("{id}:{secret}"));
        req = req.header(header::AUTHORIZATION, format!("Basic {raw}"));
    }
    app.send(req.body(Body::from(body)).unwrap()).await
}

/// An authorization without PKCE, as a server with a secret asks for one, and its code.
async fn plain_code(b: &mut Browser<'_>, scope: &str) -> String {
    let csrf = b.csrf().await;
    let spaced = scope.replace('+', " ");
    let pairs = [
        ("csrf", csrf.as_str()),
        ("client_id", "stardance"),
        ("redirect_uri", BACK),
        ("response_type", "code"),
        ("scope", &spaced),
        ("decision", "authorize"),
    ];
    let res = b.post("/oauth/authorize", &pairs).await;
    let q = query_of(&sent_to(&res));
    assert!(!q.contains_key("state"), "none was sent");
    q["code"].clone()
}

#[tokio::test]
async fn a_client_proves_itself_with_its_secret_or_with_pkce() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    let secret = connections::new_secret(&app.st.pool, None, "stardance", "test").await.unwrap();
    assert!(secret.starts_with("pls_"));
    assert_eq!(app.st.pool.get().await.unwrap().query_one("SELECT count(*) FROM programs WHERE client_secret_hash = $1", &[&secret]).await.unwrap().get::<_, i64>(0), 0);
    let form_type = "application/x-www-form-urlencoded";
    let fields = |code: &str, extra: &[(&str, &str)]| {
        let mut pairs = vec![("grant_type", "authorization_code"), ("code", code), ("redirect_uri", BACK)];
        pairs.extend_from_slice(extra);
        form(&pairs)
    };

    let code = plain_code(&mut ada, "profile+read").await;
    for (extra, basic) in [
        (vec![("client_id", "stardance")], None),
        (vec![("client_id", "stardance"), ("client_secret", "pls_wrong")], None),
        (vec![], Some(("stardance", "pls_wrong"))),
        (vec![("client_id", "nobody"), ("client_secret", secret.as_str())], None),
    ] {
        let res = token_post(&app, form_type, basic, fields(&code, &extra)).await;
        assert_eq!((res.status, res.json()["error"].as_str()), (StatusCode::UNAUTHORIZED, Some("invalid_client")), "{extra:?}");
    }
    let two = token_post(&app, form_type, Some(("stardance", &secret)), fields(&code, &[("client_id", "other")])).await;
    assert_eq!(two.json()["error"], "invalid_request");
    // None of those spent the code.
    let res = token_post(&app, form_type, Some(("stardance", &secret)), fields(&code, &[])).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let body = res.json();
    assert_eq!(body["scope"], "profile read");
    assert!(body["created_at"].is_i64());
    let token = body["access_token"].as_str().unwrap().to_owned();
    let me = app.api(Method::GET, "/api/v1/authenticated/me", None, Some(&token)).await.json();
    assert_eq!((me["username"].as_str(), me["emails"].clone(), me["slack_id"].as_str()), (Some("ada"), json!(["ada@example.test"]), Some("U0TEST")));
    assert_eq!(me["github_username"], Value::Null);
    assert!(me["trust_factor"]["trust_level"].is_string());
    // The same code again ends what it made.
    assert_eq!(token_post(&app, form_type, Some(("stardance", &secret)), fields(&code, &[])).await.json()["error"], "invalid_grant");
    assert_eq!(hours(&app, &token).await.status, StatusCode::UNAUTHORIZED);

    // JSON, with the secret in the body.
    let code = plain_code(&mut ada, "read").await;
    let json_body = json!({ "grant_type": "authorization_code", "code": code, "redirect_uri": BACK,
        "client_id": "stardance", "client_secret": secret });
    let res = token_post(&app, "application/json", None, json_body.to_string()).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.json()["scope"], "read");

    // With a challenge the verifier must match even when the secret does, and a wrong secret is never ignored.
    let code = allow(&mut ada).await;
    let res = token_post(&app, form_type, None, fields(&code, &[("client_id", "stardance"), ("client_secret", "pls_wrong"), ("code_verifier", VERIFIER)])).await;
    assert_eq!(res.json()["error"], "invalid_client");
    let res = token_post(&app, form_type, None, fields(&code, &[("client_id", "stardance"), ("client_secret", &secret)])).await;
    assert_eq!(res.json()["error_description"], "Missing required parameter: code_verifier.");

    // A new secret ends the old one.
    let code = plain_code(&mut ada, "read").await;
    connections::new_secret(&app.st.pool, None, "stardance", "test").await.unwrap();
    let res = token_post(&app, form_type, Some(("stardance", &secret)), fields(&code, &[])).await;
    assert_eq!(res.json()["error"], "invalid_client");
    app.finish().await;
}

#[tokio::test]
async fn connecting_again_keeps_what_was_allowed_and_unknown_scopes_are_refused() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    let secret = connections::new_secret(&app.st.pool, None, "stardance", "test").await.unwrap();
    let trade = |code: String| {
        let body = form(&[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", BACK)]);
        token_post(&app, "application/x-www-form-urlencoded", Some(("stardance", &secret)), body)
    };
    // No scope at all means profile.
    let code = plain_code(&mut ada, "").await;
    assert_eq!(trade(code).await.json()["scope"], "profile");
    programs::set_verified(&app.st.pool, None, "stardance", true, "test").await.unwrap();
    let page = ada.get(&link("stardance", BACK).replace("scope=read", "scope=review")).await;
    assert!(page.body.contains("Your profile") && page.body.contains("Your whole record, for review"), "the sum of both");
    let code = plain_code(&mut ada, "review").await;
    assert_eq!(trade(code).await.json()["scope"], "profile review");
    assert_eq!(ada.get(&link("stardance", BACK).replace("scope=read", "scope=read+admin")).await.status, StatusCode::BAD_REQUEST);
    // A verified program carries no warning.
    programs::set_verified(&app.st.pool, None, "stardance", true, "test").await.unwrap();
    assert!(!ada.get(&link("stardance", BACK)).await.body.contains("Not verified"));
    app.finish().await;
}

#[tokio::test]
async fn connecting_again_keeps_the_old_token_and_disconnecting_ends_both() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    let first = connected(&app, &mut ada).await;
    let code = allow(&mut ada).await;
    assert_eq!(hours(&app, &first).await.status, StatusCode::OK, "answering the question ends nothing yet");
    let second = exchange(&app, &code).await.json()["access_token"].as_str().unwrap().to_owned();
    assert_ne!(first, second);
    assert_eq!(hours(&app, &first).await.status, StatusCode::OK);
    assert_eq!(hours(&app, &second).await.status, StatusCode::OK);

    // Disconnecting ends a code that was never traded as well.
    let code = allow(&mut ada).await;
    let id = ada.get("/api/app/apps").await.json()[0]["id"].as_i64().unwrap();
    let csrf = csrf_of(&mut ada).await;
    let res = post_json(&ada, "/api/app/apps/disconnect", json!({ "id": id, "csrf": csrf }), &app.url).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(exchange(&app, &code).await.status, StatusCode::BAD_REQUEST);
    assert_eq!(live_grants(&app).await, 0);
    for token in [&first, &second] {
        assert_eq!(hours(&app, token).await.status, StatusCode::UNAUTHORIZED);
    }
    app.finish().await;
}

#[tokio::test]
async fn clients_may_encode_and_spell_their_headers_as_the_standard_lets_them() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    let secret = connections::new_secret(&app.st.pool, None, "stardance", "test").await.unwrap();
    let code = plain_code(&mut ada, "read").await;
    let body = form(&[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", BACK)]);
    let encoded = (secret.replace('_', "%5F"), "star%64ance");
    let res = token_post(&app, "application/x-www-form-urlencoded", Some((encoded.1, &encoded.0)), body).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let token = res.json()["access_token"].as_str().unwrap().to_owned();

    let read = |auth: String| Request::get("/api/v1/authenticated/hours").header(header::AUTHORIZATION, auth).body(Body::empty()).unwrap();
    let res = app.send(read(format!("bearer {token}"))).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    for path in ["/api/v1/authenticated/hours", "/api/v1/program/key"] {
        let res = app.api(Method::GET, path, None, Some("app_nope")).await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED, "{path}: {}", res.body);
        assert_eq!(res.headers.get(header::WWW_AUTHENTICATE).map(|v| v.to_str().unwrap()), Some("Bearer"), "{path}");
    }
    app.finish().await;
}

#[tokio::test]
async fn hours_and_projects_take_the_dates_a_client_has() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    let token = connected(&app, &mut ada).await;
    let get = |path: &str| {
        let path = format!("/api/v1/authenticated/{path}");
        let (app, token) = (&app, &token);
        async move { app.api(Method::GET, &path, None, Some(token)).await }
    };
    let days = get("hours?start_date=2026-05-01&end_date=2026-06-02").await.json();
    let stamped = get("hours?start_date=2026-05-01T23:00:00Z&end_date=2026-06-02T01:00:00Z").await;
    assert_eq!((stamped.status, stamped.json()), (StatusCode::OK, days), "{}", stamped.body);

    let named = get("projects?start=2026-05-01&end=2026-05-02").await.json();
    assert_eq!(get("projects?start_date=2026-05-01&end_date=2026-05-02").await.json(), named);
    assert_ne!(named, get("projects").await.json(), "the window was read");
    app.finish().await;
}

/// Two working tokens of one connection.
async fn two_tokens(app: &TestApp, b: &mut Browser<'_>) -> [String; 2] {
    let both = [connected(app, b).await, connected(app, b).await];
    for token in &both {
        assert_eq!(hours(app, token).await.status, StatusCode::OK);
    }
    both
}

async fn dead(app: &TestApp, tokens: &[String], why: &str) {
    for token in tokens {
        assert_eq!(hours(app, token).await.status, StatusCode::UNAUTHORIZED, "{why}");
    }
}

#[tokio::test]
async fn whatever_ends_a_connection_ends_every_token_of_it() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;

    // The program, with the older token and then with the newer.
    for which in [0, 1] {
        let both = two_tokens(&app, &mut ada).await;
        assert_eq!(revoke(&app, &both[which], "stardance").await.status, StatusCode::OK);
        dead(&app, &both, "revoked by the program").await;
    }

    // An old dead token ends nothing of a later connection.
    let gone = two_tokens(&app, &mut ada).await;
    assert_eq!(revoke(&app, &gone[0], "stardance").await.status, StatusCode::OK);
    let both = two_tokens(&app, &mut ada).await;
    assert_eq!(revoke(&app, &gone[0], "stardance").await.status, StatusCode::OK);
    assert_eq!(hours(&app, &both[1]).await.status, StatusCode::OK);
    dead(&app, &gone, "a new sign-in revives nothing").await;

    // Staff or a lead taking the address away.
    connections::set_addresses(&app.st.pool, None, "stardance", &["https://new.example.com/cb".into()], "lead").await.unwrap();
    connections::set_addresses(&app.st.pool, None, "stardance", &[BACK.into()], "test").await.unwrap();
    dead(&app, &both, "the address was removed").await;

    // Idle.
    let both = two_tokens(&app, &mut ada).await;
    app.exec("UPDATE app_grants SET expires_at = now() - interval '1 second'").await;
    dead(&app, &both, "unused too long").await;
    jobs::cleanup(&app.st).await.unwrap();

    // A ban.
    let both = two_tokens(&app, &mut ada).await;
    app.exec("UPDATE users SET trust = 'banned'").await;
    dead(&app, &both, "banned").await;
    let c = app.st.pool.get().await.unwrap();
    for token in &both {
        assert!(connections::by_token(&c, token).await.unwrap().is_none());
        assert!(connections::by_token_any_trust(&c, token).await.unwrap().unwrap().banned);
    }
    drop(c);
    app.finish().await;
}

#[tokio::test]
async fn a_replayed_code_ends_the_tokens_carried_past_it() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    let code = allow(&mut ada).await;
    let first = exchange(&app, &code).await.json()["access_token"].as_str().unwrap().to_owned();
    let second = connected(&app, &mut ada).await;
    let c = app.st.pool.get().await.unwrap();
    assert!(!connections::by_token_any_trust(&c, &first).await.unwrap().unwrap().banned);
    drop(c);
    // The first code again, after a later sign-in has replaced its grant.
    assert_eq!(exchange(&app, &code).await.status, StatusCode::BAD_REQUEST);
    dead(&app, &[first, second], "replayed").await;
    assert_eq!(actions(&app).await.last().unwrap(), "app.replay");
    app.finish().await;
}

/// `GET /oauth/authorize` for a program that is sent straight back: the code.
async fn straight_back(b: &mut Browser<'_>, path: &str) -> String {
    let res = b.get(path).await;
    assert_eq!(res.status, StatusCode::FOUND, "{path}: {}", res.body);
    let to = res.location();
    assert!(to.starts_with(&format!("{BACK}?code=apc_")), "{to}");
    let q = query_of(&to);
    assert_eq!(q["state"], STATE);
    q["code"].clone()
}

async fn asks(b: &mut Browser<'_>, path: &str) {
    let res = b.get(path).await;
    assert_eq!(res.status, StatusCode::OK, "{path}: {}", res.body);
    assert!(res.body.contains(">Authorize</button>"), "{path}");
}

#[tokio::test]
async fn a_connected_app_is_sent_straight_back_for_no_more_than_was_allowed() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    let other = "https://other.example.com/cb";
    connections::set_addresses(&app.st.pool, None, "stardance", &[BACK.into(), other.into()], "test").await.unwrap();
    let path = link("stardance", BACK);
    let scoped = |scope: &str| path.replace("scope=read", &format!("scope={scope}"));

    // A code not traded yet is not a connection.
    let code = allow(&mut ada).await;
    asks(&mut ada, &path).await;
    let first = exchange(&app, &code).await.json()["access_token"].as_str().unwrap().to_owned();

    let code = straight_back(&mut ada, &path).await;
    assert_eq!(actions(&app).await.last().unwrap(), "app.connect");
    let c = app.st.pool.get().await.unwrap();
    let silent: i64 = c
        .query_one("SELECT count(*) FROM audit_log WHERE action = 'app.connect' AND detail->>'without_page' = 'true'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(silent, 1);
    drop(c);
    // The usual checks hold: PKCE for the code, and a link that doesn't check out goes nowhere.
    let res = exchange(&app, &code).await;
    assert_eq!((res.status, res.json()["scope"].as_str()), (StatusCode::OK, Some("read")), "{}", res.body);
    assert_eq!(hours(&app, &first).await.status, StatusCode::OK);
    assert_eq!(ada.get(&path.replace("S256", "plain")).await.status, StatusCode::BAD_REQUEST);

    // Wider asks, as does no scope, which means profile.
    asks(&mut ada, &scoped("profile+read")).await;
    asks(&mut ada, &scoped("")).await;
    programs::set_verified(&app.st.pool, None, "stardance", true, "test").await.unwrap();
    asks(&mut ada, &scoped("review")).await;

    // Another address shows the page, and its tokens are its own.
    let elsewhere = link("stardance", other);
    let csrf = ada.get(&elsewhere).await.csrf();
    let challenge = pkce::challenge(VERIFIER);
    let res = ada.post("/oauth/authorize", &answer(&csrf, &challenge, "authorize", &[("redirect_uri", other)])).await;
    let code = query_of(&sent_to(&res))["code"].clone();
    assert_eq!(exchange_with(&app, &code, VERIFIER, "stardance", other).await.status, StatusCode::OK);
    dead(&app, &[first], "tokens are not carried to another address").await;
    asks(&mut ada, &path).await;

    // Signed out, the person signs in first. Banned, they can't, and get no code.
    let signed_out = app.browser().get(&elsewhere).await;
    assert!(signed_out.location().starts_with("/auth/login?next="), "{}", signed_out.location());
    straight_back_to(&mut ada, &elsewhere, other).await;
    app.exec("UPDATE users SET trust = 'banned'").await;
    let before = all_grants(&app).await;
    assert!(ada.get(&elsewhere).await.location().starts_with("/auth/login?next="));
    assert_eq!(all_grants(&app).await, before);
    app.finish().await;
}

async fn straight_back_to(b: &mut Browser<'_>, path: &str, address: &str) {
    let res = b.get(path).await;
    assert_eq!(res.status, StatusCode::FOUND, "{}", res.body);
    assert!(res.location().starts_with(&format!("{address}?code=apc_")), "{}", res.location());
}

#[tokio::test]
async fn the_whole_record_is_not_reopened_on_an_old_approval() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    programs::set_verified(&app.st.pool, None, "stardance", true, "test").await.unwrap();
    let review = link("stardance", BACK).replace("scope=read", "scope=review");
    let csrf = ada.csrf().await;
    let challenge = pkce::challenge(VERIFIER);
    let pairs = answer(&csrf, &challenge, "authorize", &[("scope", "review")]);
    let mut with_terms = pairs.clone();
    with_terms.push(("review_terms", "1"));
    let res = ada.post("/oauth/authorize", &with_terms).await;
    assert_eq!(exchange(&app, &query_of(&sent_to(&res))["code"]).await.status, StatusCode::OK);
    straight_back(&mut ada, &review).await;

    app.exec("UPDATE app_grants SET review_terms = 0").await;
    asks(&mut ada, &review).await;
    let c = app.st.pool.get().await.unwrap();
    let opened: i64 =
        c.query_one("SELECT count(*) FROM app_grants WHERE revoked_at IS NULL AND review_terms > 0", &[]).await.unwrap().get(0);
    assert_eq!(opened, 0);
    drop(c);
    app.finish().await;
}

async fn info(app: &TestApp, token: &str) -> Resp {
    app.api(Method::GET, "/oauth/token/info", None, Some(token)).await
}

async fn introspect(app: &TestApp, token: &str, basic: Option<(&str, &str)>, bearer: Option<&str>) -> Resp {
    let mut req = Request::post("/oauth/introspect").header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    if let Some((id, secret)) = basic {
        let pair = base64::engine::general_purpose::STANDARD.encode(format!("{id}:{secret}"));
        req = req.header(header::AUTHORIZATION, format!("Basic {pair}"));
    }
    if let Some(own) = bearer {
        req = req.header(header::AUTHORIZATION, format!("Bearer {own}"));
    }
    app.send(req.body(Body::from(form(&[("token", token)]))).unwrap()).await
}

#[tokio::test]
async fn a_program_asks_only_about_its_own_tokens() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    let address = "https://other.example.com/cb";
    register(&app, "other", "Other", address).await;
    let mine = connections::new_secret(&app.st.pool, None, "stardance", "test").await.unwrap();
    let theirs = connections::new_secret(&app.st.pool, None, "other", "test").await.unwrap();
    let [first, second] = two_tokens(&app, &mut ada).await;

    let res = info(&app, &first).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let body = res.json();
    assert_eq!(body["resource_owner_id"], user_id(&app, "ada").await);
    assert_eq!((body["scope"].clone(), body["application"]["uid"].as_str()), (json!(["read"]), Some("stardance")));
    assert!(body["expires_in"].as_i64().unwrap() > 504_000_000 && body["created_at"].is_i64());
    let res = info(&app, "app_nope").await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        res.json(),
        json!({ "error": "invalid_token", "error_description": "The access token is invalid", "state": "unauthorized" })
    );

    let res = introspect(&app, &first, Some(("stardance", &mine)), None).await;
    let body = res.json();
    assert_eq!((body["active"].clone(), body["scope"].as_str(), body["client_id"].as_str()), (json!(true), Some("read"), Some("stardance")));
    assert_eq!(body["exp"].as_i64().unwrap() - body["iat"].as_i64().unwrap(), 504_911_232);
    assert_eq!(introspect(&app, &first, None, Some(&second)).await.json()["active"], true);
    for token in [first.as_str(), "app_nope"] {
        let res = introspect(&app, token, Some(("other", &theirs)), None).await;
        assert_eq!((res.status, res.json()), (StatusCode::OK, json!({ "active": false })));
    }
    assert_eq!(introspect(&app, &first, None, Some(&first)).await.status, StatusCode::UNAUTHORIZED, "not about itself");
    assert_eq!(introspect(&app, &first, Some(("stardance", "pls_wrong")), None).await.json()["error"], "invalid_client");
    assert_eq!(introspect(&app, &first, None, None).await.json()["error"], "invalid_request");

    // Another program's bearer token.
    let csrf = ada.csrf().await;
    let challenge = pkce::challenge(VERIFIER);
    let pairs = answer(&csrf, &challenge, "authorize", &[("client_id", "other"), ("redirect_uri", address)]);
    let code = query_of(&sent_to(&ada.post("/oauth/authorize", &pairs).await))["code"].clone();
    let res = exchange_with(&app, &code, VERIFIER, "other", address).await;
    let foreign = res.json()["access_token"].as_str().unwrap().to_owned();
    assert_eq!(introspect(&app, &first, None, Some(&foreign)).await.json()["error"], "invalid_token");
    app.finish().await;
}

#[tokio::test]
async fn token_errors_and_parameters_are_doorkeepers() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    let form_type = "application/x-www-form-urlencoded";
    for (body, error, description) in [
        ("", "invalid_request", "Missing required parameter: grant_type."),
        ("grant_type=password", "unsupported_grant_type", "The authorization grant type is not supported by the authorization server."),
        ("grant_type=authorization_code", "invalid_request", "Missing required parameter: code."),
        ("grant_type=authorization_code&code=apc_x", "invalid_request", "Missing required parameter: redirect_uri."),
    ] {
        let res = token_post(&app, form_type, None, body.into()).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(res.json(), json!({ "error": error, "error_description": description }), "{body}");
        assert!(res.headers[header::WWW_AUTHENTICATE].to_str().unwrap().starts_with("Bearer realm=\"Doorkeeper\""));
    }
    // Rails reads the query as well as the body.
    let code = allow(&mut ada).await;
    let query = form(&[("grant_type", "authorization_code"), ("code", &code), ("client_id", "stardance"), ("redirect_uri", BACK)]);
    let body = form(&[("code_verifier", VERIFIER)]);
    let res = app
        .send(Request::post(format!("/oauth/token?{query}")).header(header::CONTENT_TYPE, form_type).body(Body::from(body)).unwrap())
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    app.finish().await;
}

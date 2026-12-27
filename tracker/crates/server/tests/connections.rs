mod common;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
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

async fn seed(app: &TestApp, user: i64) {
    app.exec(&format!(
        "INSERT INTO projects (user_id, id, first_seen, last_seen) VALUES
            ({user}, 'ada/game', 1, 3), ({user}, 'ada/diary', 1, 2), ({user}, 'ada/secret', 1, 1);
         UPDATE projects SET hidden = TRUE WHERE user_id = {user} AND id = 'ada/secret';
         INSERT INTO user_days (user_id, day, project, class, seconds) VALUES
            ({user}, '2026-05-01', 'ada/game', 'editing', 100),
            ({user}, '2026-06-01', 'ada/game', 'editing', 3600),
            ({user}, '2026-06-01', 'ada/game', 'testing', 600),
            ({user}, '2026-06-01', 'ada/game', 'agent', 9000),
            ({user}, '2026-06-02', 'ada/game', 'terminal', 60),
            ({user}, '2026-06-02', 'ada/diary', 'editing', 7200),
            ({user}, '2026-06-02', 'ada/secret', 'editing', 500),
            ({user}, '2026-06-02', '', 'editing', 40);"
    ))
    .await;
}

/// Ada, signed in, with two projects and a hidden one, and Stardance registered.
async fn setup(app: &TestApp) -> Browser<'_> {
    register(app, "stardance", "Stardance", BACK).await;
    let mut ada = app.browser();
    ada.sign_in("Ada", "ada@example.test").await;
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
    let csrf = b.get(&link("stardance", BACK)).await.csrf();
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
    app.api(Method::GET, "/api/v1/authenticated/hours", None, Some(token)).await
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
    let ada_id = user_id(&app, "ada").await;

    let page = ada.get(&link("stardance", BACK)).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert_eq!(page.headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(page.headers[header::X_FRAME_OPTIONS], "DENY", "the page can't be framed and clicked through");
    assert!(page.headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap().contains("frame-ancestors 'none'"));
    assert!(page.body.contains("Stardance wants to connect"), "{}", page.body);
    assert!(page.body.contains("hours.example.com"), "it says where the hours go");
    assert!(page.body.contains("Total time and time per project"));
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
    assert!(body.get("expires_in").is_none(), "reading renews the token, so no date is promised");

    let read = hours(&app, &token).await;
    assert_eq!(read.status, StatusCode::OK, "{}", read.body);
    assert_eq!(read.headers[header::CACHE_CONTROL], "no-store");
    assert!(read.headers.get(header::ACCESS_CONTROL_ALLOW_ORIGIN).is_none());
    // Agent runtime (9000 s) is not counted time. The hidden project (500 s) and time with no project (40 s) are in the
    // total and are not named.
    assert_eq!(
        read.json(),
        json!({
            "id": ada_id,
            "username": "ada",
            "total_seconds": 100 + 3600 + 600 + 60 + 7200 + 500 + 40,
            "projects": [{ "name": "ada/diary", "total_seconds": 7200 }, { "name": "ada/game", "total_seconds": 4360 }],
        })
    );
    hours(&app, &token).await;

    let listed = ada.get("/api/app/apps").await;
    assert_eq!(listed.status, StatusCode::OK);
    let listed = listed.json();
    assert_eq!(listed[0]["app"], "Stardance");
    assert_eq!(listed[0]["host"], "hours.example.com");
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
        good.replace(STATE, "short"),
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
    seed(&app, user_id(&app, "ada").await).await;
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
    assert!(!q.contains_key("code"));
    assert_eq!(all_grants(&app).await, 0);
    assert_eq!(actions(&app).await, ["app.deny"]);

    // Authorized before is not authorized again: the question comes back.
    let token = connected(&app, &mut ada).await;
    let again = ada.get(&link("stardance", BACK)).await;
    assert_eq!(again.status, StatusCode::OK);
    assert!(again.body.contains("Stardance wants to connect") && !again.body.contains("http-equiv=\"refresh\""));
    assert_eq!(all_grants(&app).await, 1);
    assert_eq!(hours(&app, &token).await.status, StatusCode::OK);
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

    for path in [
        "/api/v1/users/my/stats",
        "/api/v1/users/ada/stats",
        "/api/v1/users/ada/projects",
        "/api/v1/users/ada/spans",
        "/api/v1/device/me",
        "/api/app/me",
        "/api/app/dashboard",
        "/api/app/apps",
    ] {
        let res = app.api(Method::GET, path, None, Some(&token)).await;
        assert!(matches!(res.status, StatusCode::UNAUTHORIZED | StatusCode::NOT_FOUND), "{path} {}: {}", res.status, res.body);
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

    // The app can revoke its own token. Another app's name, or a token that means nothing, gets the same answer and
    // changes nothing.
    for (sent, client) in [(token.as_str(), "other"), ("app_nope", "stardance")] {
        let res = revoke(&app, sent, client).await;
        assert_eq!((res.status, res.json()), (StatusCode::OK, json!({})));
    }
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
    assert_eq!(hours(&app, &second).await.status, StatusCode::UNAUTHORIZED, "the newest answer replaces the one before");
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
    let mut limited = None;
    for n in 0..40 {
        let res = hours(&app, &token).await;
        if res.status == StatusCode::TOO_MANY_REQUESTS {
            assert!(res.headers.contains_key(header::RETRY_AFTER));
            limited = Some(n);
            break;
        }
        assert_eq!(res.status, StatusCode::OK);
    }
    assert_eq!(limited, Some(30), "a burst of 30 per connection");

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

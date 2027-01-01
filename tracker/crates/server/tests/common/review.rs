//! People and programs for the tests. All data here is made up.

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use parallax_core::pkce;
use parallax_server::util::urlenc;
use parallax_server::{accounts, programs, util::now};
use serde_json::{json, Value};

use super::{form, query_of, user_id, Browser, Resp, TestApp};

pub const DAY: f64 = 86_400.0;
pub const H: f64 = 3600.0;
const BACK: &str = "https://hours.example.com/callback";

pub struct Person<'a> {
    pub browser: Browser<'a>,
    pub id: i64,
    pub username: String,
    pub token: String,
    pub csrf: String,
}

impl Person<'_> {
    pub async fn get(&mut self, path: &str) -> Resp {
        self.browser.get(path).await
    }

    pub async fn read(&mut self, path: &str) -> Value {
        let res = self.get(path).await;
        assert_eq!(res.status, StatusCode::OK, "{path}: {}", res.body);
        res.json()
    }

    /// A JSON write, with the session's token unless the body brings its own.
    pub async fn send(&mut self, path: &str, mut body: Value) -> Resp {
        if body.get("csrf").is_none() {
            body["csrf"] = json!(self.csrf);
        }
        let app = self.browser.app;
        let cookies = self.browser.jar.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
        let req = Request::post(path)
            .header(header::COOKIE, cookies)
            .header(header::ORIGIN, &app.url)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        app.send(req).await
    }

    pub async fn write(&mut self, path: &str, body: Value) -> Value {
        ok(&self.send(path, body).await)
    }
}

pub async fn person<'a>(app: &'a TestApp, name: &str) -> Person<'a> {
    let mut browser = app.browser();
    let username = name.to_lowercase();
    browser.sign_in(name, &format!("{username}@example.test")).await;
    let token = browser.pair("laptop").await;
    let id = user_id(app, &username).await;
    let csrf = browser.get("/api/app/me").await.json()["csrf"].as_str().unwrap().to_string();
    Person { browser, id, username, token, csrf }
}

/// A role on the site itself, which gives no way into any program.
pub async fn site_role(app: &TestApp, p: &Person<'_>, role: &str) {
    accounts::grant(&app.st.pool, None, &p.username, role, "test").await.unwrap();
}

pub struct Program {
    pub slug: String,
    pub key: String,
}

/// A verified program named after its slug, with a return address and a key.
pub async fn program(app: &TestApp, slug: &str) -> Program {
    programs::create(&app.st.pool, None, slug, &slug.to_uppercase(), "test").await.unwrap();
    app.exec(&format!("UPDATE programs SET verified = TRUE, redirect_uris = ARRAY['{BACK}'] WHERE slug = '{slug}'")).await;
    let key = programs::new_key(&app.st.pool, None, slug, None, "test").await.unwrap().0;
    Program { slug: slug.into(), key }
}

/// `role` is lead, reviewer or fraud, or `final` for a reviewer with that marker.
pub async fn member(app: &TestApp, program: &Program, p: &Person<'_>, role: &str) {
    let (role, markers) = if role == "final" { ("reviewer", "{final}") } else { (role, "{}") };
    app.exec(&format!(
        "INSERT INTO program_members (program_id, user_id, role, markers) SELECT id, {}, '{role}', '{markers}' FROM programs WHERE slug = '{}'",
        p.id, program.slug
    ))
    .await;
}

/// The participant has connected the program, as after the consent page. `scopes` as `{profile,read,review}`.
pub async fn connect(app: &TestApp, program: &Program, p: &Person<'_>, scopes: &str) {
    app.exec(&format!(
        "INSERT INTO app_grants (user_id, program_id, redirect_uri, expires_at, code_hash, code_expires_at, token_hash, scopes)
         SELECT {id}, id, '{BACK}', now() + interval '90 days', 'code-{id}-' || id, now(), 'token-{id}-' || id, '{scopes}'
         FROM programs WHERE slug = '{slug}'",
        id = p.id,
        slug = program.slug
    ))
    .await;
}

pub const ALL: &str = "{profile,read,review}";

pub async fn disconnect(app: &TestApp, program: &Program, p: &Person<'_>) {
    set_revoked(app, program, p, "now()").await;
}

pub async fn reconnect(app: &TestApp, program: &Program, p: &Person<'_>) {
    set_revoked(app, program, p, "NULL").await;
}

async fn set_revoked(app: &TestApp, program: &Program, p: &Person<'_>, to: &str) {
    app.exec(&format!(
        "UPDATE app_grants SET revoked_at = {to} WHERE user_id = {} AND program_id = (SELECT id FROM programs WHERE slug = '{}')",
        p.id, program.slug
    ))
    .await;
}

/// Midnight UTC `n` days ago.
pub fn ago(n: f64) -> f64 {
    ((now() / DAY).floor() - n) * DAY
}

pub fn date(ts: f64) -> String {
    chrono::DateTime::from_timestamp(ts as i64, 0).unwrap().format("%Y-%m-%d").to_string()
}

/// Counted time on a project, as credit would have stored it.
pub async fn counted(app: &TestApp, p: &Person<'_>, project: &str, start: f64, end: f64) {
    app.exec(&format!(
        "INSERT INTO projects (user_id, id, repo_url, first_seen, last_seen)
         VALUES ({id}, '{project}', 'https://github.com/{project}', {start}, {end})
         ON CONFLICT (user_id, id) DO UPDATE SET last_seen = GREATEST(projects.last_seen, {end}), first_seen = LEAST(projects.first_seen, {start});
         INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule)
         SELECT id, user_id, {start}, {end}, '{project}', 'editing', 'v11' FROM devices WHERE user_id = {id}",
        id = p.id
    ))
    .await;
}

pub async fn commit(app: &TestApp, p: &Person<'_>, project: &str, sha: &str, ts: f64, added: i64) {
    app.exec(&format!(
        "INSERT INTO commits (user_id, project, sha, ts, files, added, removed) VALUES ({}, '{project}', '{sha}', {ts}, 1, {added}, 0)",
        p.id
    ))
    .await;
}

pub async fn api(app: &TestApp, program: &Program, path: &str, body: Option<Value>) -> Resp {
    let method = if body.is_some() { Method::POST } else { Method::GET };
    app.api(method, path, body, Some(&program.key)).await
}

const VERIFIER: &str = "a-verifier-of-at-least-forty-three-characters-000";

/// The person's own answer on the consent page, then the program trading its code.
pub async fn allow(app: &TestApp, p: &mut Person<'_>, program: &Program, scope: &str) {
    consent(app, p, program, scope, true).await;
}

/// As `allow`. With `shown` false the form leaves out `review_terms`, as one from a page without the sentence about the
/// whole record would.
pub async fn consent(app: &TestApp, p: &mut Person<'_>, program: &Program, scope: &str, shown: bool) {
    let challenge = pkce::challenge(VERIFIER);
    let page = p
        .get(&format!(
            "/oauth/authorize?response_type=code&client_id={}&redirect_uri={}&scope={scope}&code_challenge={challenge}&code_challenge_method=S256",
            program.slug,
            urlenc(BACK)
        ))
        .await;
    // An app that is connected for all of this is sent straight back. The form is posted all the same, as one from a page
    // opened before would be.
    let csrf = if page.status == StatusCode::FOUND {
        p.browser.csrf().await
    } else {
        assert_eq!(page.status, StatusCode::OK, "{}", page.body);
        page.csrf()
    };
    let spaced = scope.replace('+', " ");
    let mut pairs = vec![
        ("csrf", csrf.as_str()),
        ("client_id", program.slug.as_str()),
        ("redirect_uri", BACK),
        ("response_type", "code"),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("scope", spaced.as_str()),
        ("decision", "authorize"),
    ];
    if shown && page.body.contains("name=\"review_terms\" value=\"1\"") {
        pairs.push(("review_terms", "1"));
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

pub fn ok(res: &Resp) -> Value {
    assert!(res.status.is_success(), "{} {}", res.status, res.body);
    res.json()
}

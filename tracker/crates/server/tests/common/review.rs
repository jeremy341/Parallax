//! People, programs and submissions for the review tests. All data here is made up.

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use parallax_server::{accounts, programs, util::now};
use serde_json::{json, Value};

use super::{user_id, Browser, Resp, TestApp};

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

/// What a program sends for one project over the last ten days.
pub fn sent(who: &str, external: &str, project: &str, claimed: f64) -> Value {
    json!({
        "external_id": external, "participant": who, "title": "A site", "description": "What it does.\nAnd how.",
        "repo_url": format!("https://github.com/{project}"), "demo_url": "https://example.test/demo",
        "projects": [project], "from": date(ago(10.0)), "to": date(ago(1.0)), "claimed_secs": claimed as i64
    })
}

pub const INTAKE: &str = "/api/v1/program/submissions";

pub async fn api(app: &TestApp, program: &Program, path: &str, body: Option<Value>) -> Resp {
    let method = if body.is_some() { Method::POST } else { Method::GET };
    app.api(method, path, body, Some(&program.key)).await
}

/// Sends one in and answers its id.
pub async fn submit(app: &TestApp, program: &Program, p: &Person<'_>, external: &str, project: &str, claimed: f64) -> i64 {
    let res = api(app, program, INTAKE, Some(sent(&p.username, external, project, claimed))).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    res.json()["id"].as_i64().unwrap()
}

pub fn base(program: &Program, id: i64) -> String {
    format!("/api/programs/{}/submissions/{id}", program.slug)
}

/// A decision on the version the reviewer sees now.
pub async fn decide(r: &mut Person<'_>, program: &Program, id: i64, mut body: Value) -> Resp {
    let at = base(program, id);
    if body.get("version").is_none() {
        body["version"] = r.read(&at).await["version"].clone();
    }
    r.send(&format!("{at}/decision"), body).await
}

pub async fn second(r: &mut Person<'_>, program: &Program, id: i64, agree: bool, note: &str) -> Resp {
    let at = base(program, id);
    let version = r.read(&at).await["version"].clone();
    r.send(&format!("{at}/second"), json!({ "agree": agree, "note": note, "version": version })).await
}

pub fn approve() -> Value {
    json!({ "outcome": "approved" })
}

pub fn reject() -> Value {
    json!({ "outcome": "rejected", "reasons": ["outside_rules"], "message": "This program is for games." })
}

pub fn ok(res: &Resp) -> Value {
    assert!(res.status.is_success(), "{} {}", res.status, res.body);
    res.json()
}

pub fn ids(list: &Value) -> Vec<&str> {
    list.as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect()
}

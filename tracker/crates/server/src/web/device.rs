use askama::Template;
use axum::extract::{Query, State};
use axum::http::{header, HeaderValue};
use axum::response::Response;
use axum::Form;
use parallax_core::pkce;
use serde::Deserialize;

use super::{render, Base, Ctx};
use crate::auth::SignedIn;
use crate::util::{hash, random_token, Res};
use crate::St;

const GRANT_SECS: f64 = 120.0;

#[derive(Template)]
#[template(path = "device.html")]
struct DevicePage {
    base: Base,
    device: Option<Waiting>,
    done: Option<String>,
    /// The code typed matched nothing waiting.
    failed: bool,
}

/// A computer waiting to be connected.
struct Waiting {
    code: String,
    name: String,
    os: String,
    asked: String,
}

/// Codes read as `ABCD-EFGH`; people type them with or without the dash, in either case.
fn normalize(code: &str) -> String {
    let typed: String = code.chars().filter(char::is_ascii_alphanumeric).take(16).collect::<String>().to_uppercase();
    match typed.len() {
        8 => format!("{}-{}", &typed[..4], &typed[4..]),
        _ => typed,
    }
}

fn asked(secs: f64) -> String {
    match (secs / 60.0) as i64 {
        ..=0 => "just now".into(),
        1 => "1 minute ago".into(),
        n => format!("{n} minutes ago"),
    }
}

fn page_with(st: &St, ctx: &Ctx, device: Option<Waiting>, done: Option<String>, failed: bool) -> Res<Response> {
    render(&DevicePage { base: Base::new(st, ctx, "Connect a computer · Parallax"), device, done, failed })
}

/// Always asks for the code, whatever the address says: a link someone else sends must not bring up their computer.
pub async fn page(State(st): State<St>, ctx: Ctx, SignedIn(_): SignedIn) -> Res<Response> {
    page_with(&st, &ctx, None, None, false)
}

#[derive(Deserialize)]
pub struct LookupForm {
    code: String,
    csrf: String,
}

/// Shows which computer asked, and when, before anything is connected.
pub async fn lookup(State(st): State<St>, ctx: Ctx, SignedIn(s): SignedIn, Form(f): Form<LookupForm>) -> Res<Response> {
    s.check_csrf(&f.csrf)?;
    let code = normalize(&f.code);
    let c = st.pool.get().await?;
    let device = c
        .query_opt(
            "SELECT name, os, extract(epoch FROM now() - created_at)::float8 FROM device_codes
             WHERE user_code = $1 AND expires_at > now() AND approved_at IS NULL",
            &[&code],
        )
        .await?
        .map(|r| Waiting { code, name: r.get(0), os: r.get(1), asked: asked(r.get(2)) });
    let failed = device.is_none();
    page_with(&st, &ctx, device, None, failed)
}

#[derive(Deserialize)]
pub struct ApproveForm {
    code: String,
    csrf: String,
}

pub async fn approve(
    State(st): State<St>,
    ctx: Ctx,
    SignedIn(s): SignedIn,
    Form(f): Form<ApproveForm>,
) -> Res<Response> {
    s.check_csrf(&f.csrf)?;
    let code = normalize(&f.code);
    let c = st.pool.get().await?;
    let row = c
        .query_opt(
            "UPDATE device_codes SET user_id = $1, approved_at = now(), expires_at = GREATEST(expires_at, now() + interval '2 minutes')
             WHERE user_code = $2 AND expires_at > now() AND approved_at IS NULL RETURNING name",
            &[&s.user.id, &code],
        )
        .await?;
    let done: Option<String> = row.map(|r| r.get(0));
    let failed = done.is_none();
    page_with(&st, &ctx, None, done, failed)
}

#[derive(Template)]
#[template(path = "device_handoff.html")]
struct Handoff {
    base: Base,
    to: String,
}

#[derive(Deserialize)]
pub struct ConnectQ {
    port: Option<String>,
    state: Option<String>,
    challenge: Option<String>,
}

fn is_state(s: &str) -> bool {
    (16..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

#[derive(Template)]
#[template(path = "device_connect.html")]
struct ConfirmConnect {
    base: Base,
    csrf: String,
    port: u16,
    state: String,
    challenge: String,
}

#[derive(Deserialize)]
pub struct ConnectForm {
    #[serde(flatten)]
    target: ConnectQ,
    csrf: String,
}

impl ConnectQ {
    fn validated(self) -> Option<(u16, String, String)> {
        let port = self.port?.parse::<u16>().ok().filter(|p| *p >= 1024)?;
        let state = self.state.filter(|s| is_state(s))?;
        let challenge = self.challenge.filter(|c| pkce::is_challenge(c))?;
        Some((port, state, challenge))
    }
}

#[derive(Template)]
#[template(path = "device_invalid.html")]
struct InvalidConnect {
    base: Base,
}

fn invalid_connect(st: &St, ctx: &Ctx) -> Res<Response> {
    render(&InvalidConnect {
        base: Base::new(st, ctx, "Connect a computer · Parallax"),
    })
}

/// The CLI opens this landing page directly. It does not create any grants.
pub async fn connect(
    State(st): State<St>,
    ctx: Ctx,
    SignedIn(s): SignedIn,
    Query(q): Query<ConnectQ>,
) -> Res<Response> {
    let Some((port, state, challenge)) = q.validated() else {
        return invalid_connect(&st, &ctx);
    };
    let mut res = render(&ConfirmConnect {
        base: Base::new(&st, &ctx, "Connect a computer · Parallax"),
        csrf: s.csrf(),
        port,
        state,
        challenge,
    })?;
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(res)
}

/// Only an explicit same-origin form with the user's session CSRF proof may
/// create a short-lived PKCE grant for the desktop login.
pub async fn confirm_connect(
    State(st): State<St>,
    ctx: Ctx,
    SignedIn(s): SignedIn,
    Form(form): Form<ConnectForm>,
) -> Res<Response> {
    s.check_csrf(&form.csrf)?;
    let Some((port, state, challenge)) = form.target.validated() else {
        return invalid_connect(&st, &ctx);
    };
    let code = random_token("kg_")?;
    st.pool
        .get()
        .await?
        .execute(
            "INSERT INTO device_grants (code_hash, user_id, challenge, expires_at) VALUES ($1, $2, $3, now() + make_interval(secs => $4))",
            &[&hash(&code), &s.user.id, &challenge, &GRANT_SECS],
        )
        .await?;
    // A page that moves on, not a redirect: when this request is the tail of a sign-in form's redirects, Chrome holds the
    // whole chain to the form-action of the page that posted, and a hop to 127.0.0.1 fails it.
    let to = format!("http://127.0.0.1:{port}/callback?code={code}&state={state}");
    let mut res = render(&Handoff {
        base: Base::new(&st, &ctx, "Connecting · Parallax"),
        to,
    })?;
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(res)
}

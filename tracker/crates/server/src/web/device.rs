use askama::Template;
use axum::extract::{Query, State};
use axum::http::{header, HeaderValue};
use axum::response::Response;
use axum::Form;
use parallax_core::pkce;
use serde::Deserialize;

use super::{render, Base, Ctx, Message};
use crate::auth::SignedIn;
use crate::util::{hash, random_token, Res};
use crate::St;

const GRANT_SECS: f64 = 120.0;

#[derive(Template)]
#[template(path = "device.html")]
struct DevicePage {
    base: Base,
    code: String,
    device: Option<(String, String)>,
    done: Option<String>,
}

fn normalize(code: &str) -> String {
    code.trim()
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(16)
        .collect()
}

#[derive(Deserialize)]
pub struct CodeQ {
    code: Option<String>,
}

pub async fn page(
    State(st): State<St>,
    ctx: Ctx,
    SignedIn(_): SignedIn,
    Query(q): Query<CodeQ>,
) -> Res<Response> {
    let code = normalize(q.code.as_deref().unwrap_or(""));
    let c = st.pool.get().await?;
    let device = c
        .query_opt("SELECT name, os FROM device_codes WHERE user_code = $1 AND expires_at > now() AND approved_at IS NULL", &[&code])
        .await?
        .map(|r| (r.get(0), r.get(1)));
    render(&DevicePage {
        base: Base::new(&st, &ctx, "Connect a computer · Parallax"),
        code,
        device,
        done: None,
    })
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
    let base = Base::new(&st, &ctx, "Connect a computer · Parallax");
    render(&DevicePage {
        base,
        code,
        device: None,
        done: row.map(|r| r.get(0)),
    })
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

fn invalid_connect(st: &St, ctx: &Ctx) -> Res<Response> {
    render(&Message {
        base: Base::new(st, ctx, "Connect a computer · Parallax"),
        heading: "That link doesn't work".into(),
        text: "Run parallax login in a terminal to connect this computer.".into(),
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

//! The consent page at `/oauth/authorize`: which app is asking, what it will be able to read, Authorize or Deny. Nothing
//! is ever allowed without a person pressing Authorize on this page, not even for an app they allowed before.

use askama::Template;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use axum::Form;
use parallax_core::pkce;
use serde::Deserialize;
use serde_json::json;

use super::{render, Base, Ctx};
use crate::audit;
use crate::auth::{MaybeSignedIn, SignedIn};
use crate::connections::{self, Program, ACCESS_DAYS, CODE_PREFIX, CODE_SECS};
use crate::limits::{self, Bucket};
use crate::util::{err, hash, random_token, urlenc, Res};
use crate::St;

/// What an app puts in the link, and what the page's form sends back.
#[derive(Deserialize, Default)]
pub struct Ask {
    client_id: Option<String>,
    redirect_uri: Option<String>,
    response_type: Option<String>,
    state: Option<String>,
    code_challenge: Option<String>,
    code_challenge_method: Option<String>,
    scope: Option<String>,
}

/// A request that passed every check.
struct Request {
    program: Program,
    redirect_uri: String,
    state: String,
    challenge: String,
}

impl Request {
    /// This page's own address, rebuilt from checked values, to come back to after signing in.
    fn here(&self) -> String {
        format!(
            "/oauth/authorize?response_type=code&client_id={}&redirect_uri={}&state={}&code_challenge={}&code_challenge_method=S256&scope=read",
            urlenc(&self.program.slug),
            urlenc(&self.redirect_uri),
            urlenc(&self.state),
            urlenc(&self.challenge),
        )
    }
}

fn is_state(s: &str) -> bool {
    (16..=128).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'))
}

/// `Err` is the reason shown to the person, for whoever made the app. Nothing from the link is repeated in it, and a
/// link that fails any check never sends the browser anywhere.
async fn check(st: &St, a: Ask) -> Res<Result<Request, &'static str>> {
    let (Some(client_id), Some(redirect_uri)) = (a.client_id, a.redirect_uri) else {
        return Ok(Err("The app's name or return address is missing."));
    };
    if client_id.len() > 40 || redirect_uri.len() > 200 {
        return Ok(Err("The app or its return address isn't registered."));
    }
    let c = st.pool.get().await?;
    let Some(program) = connections::program_for(&c, &client_id, &redirect_uri).await? else {
        return Ok(Err("The app or its return address isn't registered."));
    };
    if a.response_type.as_deref() != Some("code") {
        return Ok(Err("response_type must be code."));
    }
    let Some(state) = a.state.filter(|s| is_state(s)) else {
        return Ok(Err("state must be 16 to 128 letters, digits, - . _ or ~."));
    };
    let challenge = a.code_challenge.filter(|c| pkce::is_challenge(c));
    let (Some(challenge), Some("S256")) = (challenge, a.code_challenge_method.as_deref()) else {
        return Ok(Err("A PKCE code_challenge with method S256 is required."));
    };
    if a.scope.as_deref().is_some_and(|s| s != "read") {
        return Ok(Err("The only scope is read."));
    }
    Ok(Ok(Request { program, redirect_uri, state, challenge }))
}

#[derive(Template)]
#[template(path = "connect_invalid.html")]
struct InvalidPage {
    base: Base,
    why: &'static str,
}

fn invalid(st: &St, ctx: &Ctx, why: &'static str) -> Res<Response> {
    let mut res = render(&InvalidPage { base: Base::new(st, ctx, "Connect an app · Parallax"), why })?;
    *res.status_mut() = StatusCode::BAD_REQUEST;
    Ok(res)
}

#[derive(Template)]
#[template(path = "connect.html")]
struct ConsentPage {
    base: Base,
    app: String,
    client_id: String,
    host: String,
    redirect_uri: String,
    state: String,
    challenge: String,
    days: i32,
    initial: String,
}

/// `GET /oauth/authorize`. A link that doesn't check out says so before asking anyone to sign in.
pub async fn page(State(st): State<St>, ctx: Ctx, MaybeSignedIn(s): MaybeSignedIn, Query(a): Query<Ask>) -> Res<Response> {
    let r = match check(&st, a).await? {
        Ok(r) => r,
        Err(why) => return invalid(&st, &ctx, why),
    };
    let Some(s) = s else {
        return Ok(Redirect::to(&format!("/auth/login?next={}", urlenc(&r.here()))).into_response());
    };
    limits::check(&st, Bucket::Connect, &s.user.id.to_string())?;
    render(&ConsentPage {
        base: Base::new(&st, &ctx, "Connect an app · Parallax"),
        host: crate::api::connect::host_of(&r.redirect_uri),
        days: ACCESS_DAYS,
        initial: r.program.name.chars().take(1).flat_map(char::to_uppercase).collect(),
        app: r.program.name,
        client_id: r.program.slug,
        redirect_uri: r.redirect_uri,
        state: r.state,
        challenge: r.challenge,
    })
}

#[derive(Deserialize)]
pub struct Answer {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    decision: String,
    #[serde(flatten)]
    ask: Ask,
}

#[derive(Template)]
#[template(path = "connect_back.html")]
struct BackPage {
    base: Base,
    app: String,
    allowed: bool,
    to: String,
}

/// A page that moves on, not a redirect: the policy `form-action 'self'` would stop a form's redirect to another site.
fn back(st: &St, ctx: &Ctx, app: String, allowed: bool, to: String) -> Res<Response> {
    render(&BackPage { base: Base::new(st, ctx, "Connect an app · Parallax"), app, allowed, to })
}

/// `POST /oauth/authorize`: the person's answer. Everything from the form is checked again, as if it were a new link.
pub async fn decide(State(st): State<St>, ctx: Ctx, SignedIn(s): SignedIn, Form(f): Form<Answer>) -> Res<Response> {
    s.check_csrf(&f.csrf)?;
    limits::check(&st, Bucket::Connect, &s.user.id.to_string())?;
    let r = match check(&st, f.ask).await? {
        Ok(r) => r,
        Err(why) => return invalid(&st, &ctx, why),
    };
    let allowed = match f.decision.as_str() {
        "authorize" => true,
        "deny" => false,
        _ => return Err(err(StatusCode::BAD_REQUEST, "choose Authorize or Deny")),
    };

    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    if !allowed {
        audit::log(&tx, Some(s.user.id), "app.deny", Some(s.user.id), json!({ "program": r.program.slug })).await?;
        tx.commit().await?;
        let to = format!("{}?error=access_denied&state={}", r.redirect_uri, urlenc(&r.state));
        return back(&st, &ctx, r.program.name, false, to);
    }

    let code = random_token(CODE_PREFIX)?;
    // Two answers at once take turns here, so only one connection per app is ever live.
    tx.query_one("SELECT id FROM users WHERE id = $1 FOR UPDATE", &[&s.user.id]).await?;
    // Held until commit, so staff can't take the address away between this check and the new connection.
    let still = tx
        .query_opt("SELECT 1 FROM programs WHERE id = $1 AND $2 = ANY(redirect_uris) FOR SHARE", &[&r.program.id, &r.redirect_uri])
        .await?;
    if still.is_none() {
        return invalid(&st, &ctx, "The app's settings changed. Start again from the app.");
    }
    tx.execute(
        "UPDATE app_grants SET revoked_at = now() WHERE user_id = $1 AND program_id = $2 AND revoked_at IS NULL",
        &[&s.user.id, &r.program.id],
    )
    .await?;
    let until: chrono::DateTime<chrono::Utc> = tx
        .query_one(
            "INSERT INTO app_grants (user_id, program_id, redirect_uri, expires_at, code_hash, code_challenge, code_expires_at)
             VALUES ($1, $2, $3, now() + make_interval(days => $4), $5, $6, now() + make_interval(secs => $7))
             RETURNING expires_at",
            &[&s.user.id, &r.program.id, &r.redirect_uri, &ACCESS_DAYS, &hash(&code), &r.challenge, &CODE_SECS],
        )
        .await?
        .get(0);
    let detail = json!({ "program": r.program.slug, "until": connections::stamp(until) });
    audit::log(&tx, Some(s.user.id), "app.connect", Some(s.user.id), detail).await?;
    tx.commit().await?;
    let to = format!("{}?code={code}&state={}", r.redirect_uri, urlenc(&r.state));
    back(&st, &ctx, r.program.name, true, to)
}

//! The consent page at `/oauth/authorize`: which app is asking, what it will be able to read, Authorize or Cancel.
//! Nothing is allowed without a person pressing Authorize here. An app they are connected to now, asking at the same
//! address for no more than they allowed, is sent straight back with a code and no page, as Hackatime does.

use askama::Template;
use axum::extract::{Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use axum::Form;
use deadpool_postgres::GenericClient;
use parallax_core::pkce;
use serde::Deserialize;
use serde_json::json;

use super::{render, Base, Ctx};
use crate::audit;
use crate::auth::{MaybeSignedIn, SignedIn};
use crate::connections::{self, Program, ACCESS_DAYS, CODE_PREFIX, CODE_SECS, LIVE, REVIEW_TERMS};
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
    state: Option<String>,
    challenge: Option<String>,
    scopes: Vec<String>,
}

impl Request {
    /// This page's own address, rebuilt from checked values, to come back to after signing in.
    fn here(&self) -> String {
        let mut url = format!(
            "/oauth/authorize?response_type=code&client_id={}&redirect_uri={}&scope={}",
            urlenc(&self.program.slug),
            urlenc(&self.redirect_uri),
            self.scopes.join("+"),
        );
        if let Some(state) = &self.state {
            url.push_str(&format!("&state={}", urlenc(state)));
        }
        if let Some(challenge) = &self.challenge {
            url.push_str(&format!("&code_challenge={}&code_challenge_method=S256", urlenc(challenge)));
        }
        url
    }

    /// Where the person is sent back, with the app's `state` unchanged.
    fn answer(&self, first: String) -> String {
        let state = self.state.as_deref().map(|s| format!("&state={}", urlenc(s))).unwrap_or_default();
        format!("{}?{first}{state}", self.redirect_uri)
    }
}

fn is_state(s: &str) -> bool {
    s.chars().count() <= 1024 && s.chars().all(|c| !c.is_control() && !c.is_whitespace())
}

const UNVERIFIED: &str = "Only verified programs can request the review scope.";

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
    let state = a.state.filter(|s| !s.is_empty());
    if state.as_deref().is_some_and(|s| !is_state(s)) {
        return Ok(Err("state must be at most 1,024 visible characters."));
    }
    let challenge = a.code_challenge.filter(|c| !c.is_empty());
    let method = a.code_challenge_method.filter(|m| !m.is_empty());
    match (&challenge, method.as_deref()) {
        (None, None) => {}
        (Some(c), Some("S256")) if pkce::is_challenge(c) => {}
        _ => return Ok(Err("A PKCE code_challenge must use the method S256.")),
    }
    let Some(scopes) = connections::parse_scopes(a.scope.as_deref()) else {
        return Ok(Err("The scopes are profile, read and review."));
    };
    if !program.verified && scopes.iter().any(|s| s == "review") {
        return Ok(Err(UNVERIFIED));
    }
    Ok(Ok(Request { program, redirect_uri, state, challenge, scopes }))
}

/// What the person allowed this program before, which connecting again keeps. Without `review` for a program that isn't
/// verified: its page never asks for that. Trading the code still keeps it, for when the program is verified again.
async fn allowed_before(c: &impl GenericClient, user_id: i64, program: &Program) -> Res<Vec<String>> {
    let before: Vec<String> = c
        .query_opt(
            "SELECT scopes FROM app_grants
             WHERE user_id = $1 AND program_id = $2 AND revoked_at IS NULL AND expires_at > now() AND token_hash IS NOT NULL",
            &[&user_id, &program.id],
        )
        .await?
        .map(|r| r.get(0))
        .unwrap_or_default();
    Ok(before.into_iter().filter(|s| program.verified || s != "review").collect())
}

#[derive(Template)]
#[template(path = "connect_invalid.html")]
struct InvalidPage {
    base: Base,
    why: &'static str,
}

fn invalid(st: &St, ctx: &Ctx, why: &'static str) -> Res<Response> {
    let mut res = render(&InvalidPage { base: Base::new(st, ctx, "Connect an app · Parallax"), why })?;
    *res.status_mut() = if why == UNVERIFIED { StatusCode::FORBIDDEN } else { StatusCode::BAD_REQUEST };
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
    state: Option<String>,
    challenge: Option<String>,
    scope: String,
    profile: bool,
    read: bool,
    review: bool,
    verified: bool,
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
    if let Some(to) = without_page(&st, s.user.id, &r).await? {
        return Ok((StatusCode::FOUND, [(header::LOCATION, to)]).into_response());
    }
    let c = st.pool.get().await?;
    let before = allowed_before(&c, s.user.id, &r.program).await?;
    let all = connections::union_scopes(&r.scopes.iter().map(String::as_str).collect::<Vec<_>>(), &before);
    let has = |scope: &str| all.iter().any(|s| s == scope);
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
        scope: r.scopes.join(" "),
        profile: has("profile"),
        read: has("read"),
        review: has("review"),
        verified: r.program.verified,
    })
}

/// Where to send a person who has already allowed all of this, with a new code: they are connected to the program now,
/// at this very address. The record for review also needs their approval of the current text.
async fn without_page(st: &St, user_id: i64, r: &Request) -> Res<Option<String>> {
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Takes turns with a disconnect or a ban, and with staff taking the address away.
    tx.query_opt("SELECT 1 FROM users WHERE id = $1 FOR NO KEY UPDATE", &[&user_id]).await?;
    let Some(before) = tx
        .query_opt(
            &format!(
                "SELECT g.scopes, g.review_terms
                 FROM app_grants g JOIN programs p ON p.id = g.program_id JOIN users u ON u.id = g.user_id
                 WHERE g.program_id = $1 AND g.user_id = $2 AND g.redirect_uri = $3 AND {LIVE} FOR SHARE OF p"
            ),
            &[&r.program.id, &user_id, &r.redirect_uri],
        )
        .await?
    else {
        return Ok(None);
    };
    let (scopes, terms): (Vec<String>, i32) = (before.get(0), before.get(1));
    let review = r.scopes.iter().any(|s| s == "review");
    if !r.scopes.iter().all(|s| scopes.contains(s)) || (review && !connections::record_open(&scopes, terms)) {
        return Ok(None);
    }
    let code = new_code(&tx, user_id, r, &scopes, terms).await?;
    let detail = json!({ "program": r.program.slug, "scopes": scopes, "review_terms": terms, "without_page": true });
    audit::log(&tx, Some(user_id), "app.connect", Some(user_id), detail).await?;
    tx.commit().await?;
    Ok(Some(r.answer(format!("code={code}"))))
}

/// A new grant waiting for its code to be traded.
async fn new_code(tx: &impl GenericClient, user_id: i64, r: &Request, scopes: &[String], terms: i32) -> Res<String> {
    let code = random_token(CODE_PREFIX)?;
    tx.execute(
        "INSERT INTO app_grants
             (user_id, program_id, redirect_uri, expires_at, code_hash, code_challenge, code_expires_at, scopes, review_terms)
         VALUES ($1, $2, $3, now() + make_interval(days => $4), $5, $6, now() + make_interval(secs => $7), $8, $9)",
        &[&user_id, &r.program.id, &r.redirect_uri, &ACCESS_DAYS, &hash(&code), &r.challenge, &CODE_SECS, &scopes, &terms],
    )
    .await?;
    Ok(code)
}

#[derive(Deserialize)]
pub struct Answer {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    decision: String,
    /// Sent by a page that showed the sentence about `review`.
    #[serde(default)]
    review_terms: String,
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
        let why = urlenc("The resource owner or authorization server denied the request.");
        let to = r.answer(format!("error=access_denied&error_description={why}"));
        return back(&st, &ctx, r.program.name, false, to);
    }

    // Held until commit, so staff can't take the address away between this check and the new connection.
    let still = tx
        .query_opt("SELECT 1 FROM programs WHERE id = $1 AND $2 = ANY(redirect_uris) FOR SHARE", &[&r.program.id, &r.redirect_uri])
        .await?;
    if still.is_none() {
        return invalid(&st, &ctx, "The app's settings changed. Start again from the app.");
    }
    let before = allowed_before(&tx, s.user.id, &r.program).await?;
    let scopes = connections::union_scopes(&r.scopes.iter().map(String::as_str).collect::<Vec<_>>(), &before);
    // Only a page that showed the sentence opens the record: one opened before it did not.
    let shown = f.review_terms == REVIEW_TERMS.to_string() && scopes.iter().any(|s| s == "review");
    let terms = if shown { REVIEW_TERMS } else { 0 };
    // The grant before stays until this code is traded.
    let code = new_code(&tx, s.user.id, &r, &scopes, terms).await?;
    let detail = json!({ "program": r.program.slug, "scopes": scopes, "review_terms": terms });
    audit::log(&tx, Some(s.user.id), "app.connect", Some(s.user.id), detail).await?;
    tx.commit().await?;
    let to = r.answer(format!("code={code}"));
    back(&st, &ctx, r.program.name, true, to)
}

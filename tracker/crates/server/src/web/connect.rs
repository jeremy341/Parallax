//! The consent page at `/oauth/authorize`: which app is asking, what it will be able to read, Authorize or Cancel. Nothing
//! is ever allowed without a person pressing Authorize on this page, not even for an app they allowed before.

use std::collections::HashMap;

use askama::Template;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use axum::Form;
use chrono::{Days, NaiveDate};
use deadpool_postgres::GenericClient;
use parallax_core::pkce;
use serde::Deserialize;
use serde_json::json;

use super::{render, Base, Ctx};
use crate::aliases::canon_projects;
use crate::audit;
use crate::auth::{MaybeSignedIn, SignedIn};
use crate::connections::{self, Program, ACCESS_DAYS, CODE_PREFIX, CODE_SECS};
use crate::credit::local_day;
use crate::limits::{self, Bucket};
use crate::util::{clean, err, hash, now, random_token, urlenc, Res};
use crate::{window_kinds, windows, St};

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
    /// The dates a program asks about, offered in the form. The person can change them.
    from: Option<String>,
    to: Option<String>,
}

/// A request that passed every check.
struct Request {
    program: Program,
    redirect_uri: String,
    state: Option<String>,
    challenge: Option<String>,
    scopes: Vec<String>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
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
        for (name, day) in [("from", self.from), ("to", self.to)] {
            if let Some(day) = day {
                url.push_str(&format!("&{name}={day}"));
            }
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
    let day = |d: Option<String>| d.and_then(|d| NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok());
    let (from, to) = (day(a.from), day(a.to));
    Ok(Ok(Request { program, redirect_uri, state, challenge, scopes, from, to }))
}

/// What the person allowed this program before, which connecting again keeps.
async fn allowed_before(c: &impl GenericClient, user_id: i64, program_id: i64) -> Res<Vec<String>> {
    Ok(c
        .query_opt(
            "SELECT scopes FROM app_grants
             WHERE user_id = $1 AND program_id = $2 AND revoked_at IS NULL AND expires_at > now() AND token_hash IS NOT NULL",
            &[&user_id, &program_id],
        )
        .await?
        .map(|r| r.get(0))
        .unwrap_or_default())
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
    state: Option<String>,
    challenge: Option<String>,
    scope: String,
    profile: bool,
    read: bool,
    review: bool,
    verified: bool,
    days: i32,
    initial: String,
    /// The person's projects to tick, newest first, and the dates offered.
    projects: Vec<String>,
    from: String,
    to: String,
    /// What this program already has, one line each.
    before: Vec<String>,
}

/// The dates the form opens with: what the program asked about, or the last 92 days.
fn offered(today: NaiveDate, from: Option<NaiveDate>, to: Option<NaiveDate>) -> (NaiveDate, NaiveDate) {
    let to = to.unwrap_or(today);
    let usual = to.checked_sub_days(Days::new(91)).unwrap_or(to);
    (from.filter(|f| *f <= to).unwrap_or(usual), to)
}

/// What the person ticked. Nothing ticked allows no project; the program can still send work in for review.
fn ticked(form: &HashMap<String, String>, today: NaiveDate) -> Result<Option<windows::Window>, &'static str> {
    let mut projects: Vec<String> = form.iter().filter(|(k, _)| k.starts_with("pick")).map(|(_, v)| clean(v, 200)).collect();
    projects.sort();
    projects.dedup();
    if projects.is_empty() {
        return Ok(None);
    }
    let day = |name: &str| form.get(name).and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());
    let (Some(start), Some(end)) = (day("allow_from"), day("allow_to")) else { return Err("Choose both dates.") };
    let latest = today.checked_add_days(Days::new(windows::DAYS_MAX as u64)).unwrap_or(today);
    if start > end || (end - start).num_days() >= windows::DAYS_MAX || end > latest || projects.len() > windows::PROJECTS_MAX {
        return Err("Choose dates at most a year long and ending at most a year from now, and at most 50 projects.");
    }
    Ok(Some(windows::Window { projects, start, end }))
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
    let c = st.pool.get().await?;
    let before = allowed_before(&c, s.user.id, r.program.id).await?;
    let all = connections::union_scopes(&r.scopes.iter().map(String::as_str).collect::<Vec<_>>(), &before);
    let has = |scope: &str| all.iter().any(|s| s == scope);
    let tz: chrono_tz::Tz = c
        .query_one("SELECT timezone FROM users WHERE id = $1", &[&s.user.id])
        .await?
        .get::<_, &str>(0)
        .parse()
        .unwrap_or(chrono_tz::UTC);
    let (from, to) = offered(local_day(tz, now()), r.from, r.to);
    let (mut projects, mut already) = (Vec::new(), Vec::new());
    if has("review") {
        projects = c
            .query(
                concat!("SELECT id FROM ", canon_projects!(), " p WHERE NOT hidden ORDER BY last_seen DESC, id LIMIT $2"),
                &[&s.user.id, &(windows::PROJECTS_MAX as i64)],
            )
            .await?
            .iter()
            .map(|r| r.get(0))
            .collect();
        if let Some(live) = connections::allowed(&c, r.program.id, s.user.id).await? {
            already = windows::load(&c, live.grant, s.user.id)
                .await?
                .iter()
                .map(|w| format!("{}: {} to {}", w.projects.join(", "), w.start, w.end))
                .collect();
        }
    }
    render(&ConsentPage {
        base: Base::new(&st, &ctx, "Connect an app · Parallax"),
        host: crate::api::connect::host_of(&r.redirect_uri),
        days: ACCESS_DAYS,
        initial: r.program.name.chars().take(1).flat_map(char::to_uppercase).collect(),
        projects,
        from: from.to_string(),
        to: to.to_string(),
        before: already,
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

#[derive(Deserialize)]
pub struct Answer {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    decision: String,
    #[serde(flatten)]
    ask: Ask,
    #[serde(flatten)]
    rest: HashMap<String, String>,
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
    let tz: chrono_tz::Tz = c
        .query_one("SELECT timezone FROM users WHERE id = $1", &[&s.user.id])
        .await?
        .get::<_, &str>(0)
        .parse()
        .unwrap_or(chrono_tz::UTC);
    let today = local_day(tz, now());
    let tx = c.transaction().await?;
    if !allowed {
        audit::log(&tx, Some(s.user.id), "app.deny", Some(s.user.id), json!({ "program": r.program.slug })).await?;
        tx.commit().await?;
        let to = r.answer("error=access_denied".into());
        return back(&st, &ctx, r.program.name, false, to);
    }

    let code = random_token(CODE_PREFIX)?;
    // Held until commit, so staff can't take the address away between this check and the new connection.
    let still = tx
        .query_opt("SELECT 1 FROM programs WHERE id = $1 AND $2 = ANY(redirect_uris) FOR SHARE", &[&r.program.id, &r.redirect_uri])
        .await?;
    if still.is_none() {
        return invalid(&st, &ctx, "The app's settings changed. Start again from the app.");
    }
    let before = allowed_before(&tx, s.user.id, r.program.id).await?;
    let scopes = connections::union_scopes(&r.scopes.iter().map(String::as_str).collect::<Vec<_>>(), &before);
    let window = match scopes.iter().any(|s| s == "review") {
        true => match ticked(&f.rest, today) {
            Ok(window) => window,
            Err(why) => return invalid(&st, &ctx, why),
        },
        false => None,
    };
    if let Some(w) = &window {
        // A hidden project is never named to a program, so it cannot be allowed either.
        let known: i64 = tx
            .query_one(concat!("SELECT count(*) FROM ", canon_projects!(), " p WHERE id = ANY($2) AND NOT hidden"), &[&s.user.id, &w.projects])
            .await?
            .get(0);
        if known != w.projects.len() as i64 {
            return invalid(&st, &ctx, "Some of these projects are not on your list. Go back and try again.");
        }
    }
    // A token from before keeps working until this code is traded for the next one.
    let grant: i64 = tx
        .query_one(
            "INSERT INTO app_grants (user_id, program_id, redirect_uri, expires_at, code_hash, code_challenge, code_expires_at, scopes)
             VALUES ($1, $2, $3, now() + make_interval(days => $4), $5, $6, now() + make_interval(secs => $7), $8) RETURNING id",
            &[&s.user.id, &r.program.id, &r.redirect_uri, &ACCESS_DAYS, &hash(&code), &r.challenge, &CODE_SECS, &scopes],
        )
        .await?
        .get(0);
    windows::carry(&tx, s.user.id, r.program.id, grant).await?;
    if let Some(w) = &window {
        windows::add(&tx, grant, w).await?;
        // Only a page that carried the sentence about window kinds says so: one opened before it did not.
        if f.rest.get("window_terms").is_some_and(|v| v == "1") {
            window_kinds::told(&tx, grant).await?;
        }
    }
    let detail = json!({ "program": r.program.slug, "scopes": scopes, "window": window });
    audit::log(&tx, Some(s.user.id), "app.connect", Some(s.user.id), detail).await?;
    tx.commit().await?;
    let to = r.answer(format!("code={code}"));
    back(&st, &ctx, r.program.name, true, to)
}

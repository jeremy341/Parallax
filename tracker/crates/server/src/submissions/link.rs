//! A program's submit link, `/submit/{slug}`. Its own form sends a person here; they sign in, pick the project and land
//! back on that form with the review page and the hours filled in. Pressing Send is their permission for the program to
//! review what they sent: it needs no app, no key and no code on the program's side.
//!
//! The form's address comes from the program's settings and never from the link, so nobody can send a person elsewhere
//! with what they typed.

use std::collections::HashMap;

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use axum::Form;
use chrono::{Days, NaiveDate};
use deadpool_postgres::Pool;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio_postgres::GenericClient;

use super::api::{self, In, LINK_ID};
use super::{refuse, run, time};
use crate::aliases::canon_projects;
use crate::auth::{MaybeSignedIn, SignedIn};
use crate::credit::local_day;
use crate::limits::{self, Bucket};
use crate::programs::{self, Key};
use crate::util::{clean, hash, now, short, urlenc, Res};
use crate::web::{render, Base, Ctx};
use crate::{audit, connections, outbound, St};

const FORM_URL_MAX: usize = 2000;
/// The names a program can put in its form's address, each replaced by that part of the submission.
const PLACEHOLDERS: [&str; 9] =
    ["hours", "review_url", "submission_id", "project", "title", "repo_url", "demo_url", "description", "username"];
/// The first day offered is this many before today, the most a submission can span.
const BACK_DAYS: u64 = 91;
const PROJECTS_LISTED: i64 = 30;

/// The form's address as it will be opened. Empty turns the link off; `Err` says what to change.
fn check_form_url(raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(String::new());
    }
    let long = || format!("The address can be at most {FORM_URL_MAX} characters.");
    if raw.len() > FORM_URL_MAX {
        return Err(long());
    }
    // Plain http only on the developer's own computer, as for return addresses.
    let local = reqwest::Url::parse(raw).ok().filter(|u| {
        u.scheme() == "http"
            && matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
            && u.username().is_empty()
            && u.password().is_none()
    });
    let url = match local {
        Some(url) => url,
        None => outbound::parse_target(raw).map_err(|e| e.message().to_string())?,
    };
    if url.fragment().is_some() {
        return Err("Remove the # part of the address.".into());
    }
    let url = url.to_string();
    if url.len() > FORM_URL_MAX {
        return Err(long());
    }
    let (base, mut query) = url.split_once('?').unwrap_or((&url, ""));
    // The parser writes a brace outside the query as %7B.
    if base.contains('{') || base.contains("%7B") {
        return Err("Put names like {hours} only after the ? in the address.".into());
    }
    while let Some(at) = query.find(['{', '}']) {
        match query[at..].strip_prefix('{').and_then(|rest| rest.split_once('}')) {
            Some((name, after)) if PLACEHOLDERS.contains(&name) => query = after,
            _ => {
                let names = PLACEHOLDERS.map(|p| format!("{{{p}}}")).join(", ");
                return Err(format!("The names that can stand in the address are {names}."));
            }
        }
    }
    Ok(url)
}

/// The address with every name replaced, once: what a person typed is never read for names.
fn fill(form_url: &str, value: impl Fn(&str) -> String) -> String {
    let mut out = String::new();
    let mut rest = form_url;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        match after.split_once('}') {
            Some((name, tail)) => {
                out.push_str(&urlenc(&value(name)));
                rest = tail;
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Sets, or with nothing turns off, the program's submit link. A lead's change.
pub(crate) async fn set_form(pool: &Pool, actor: i64, slug: &str, raw: &str) -> Res<String> {
    let url = check_form_url(raw).map_err(|e| refuse(&e))?;
    let mut c = pool.get().await?;
    let tx = c.transaction().await?;
    if tx.execute("UPDATE programs SET form_url = $2 WHERE slug = $1 AND form_url <> $2", &[&slug, &url]).await? > 0 {
        audit::log(&tx, Some(actor), "program.form", None, json!({ "program": slug, "form_url": url })).await?;
        let what = if url.is_empty() { "Turned the submit link off" } else { "Changed the submit link's form" };
        programs::changed(&tx, slug, Some(actor), "lead", what, Some(&url).filter(|u| !u.is_empty()).map(String::as_str))
            .await?;
    }
    tx.commit().await?;
    Ok(url)
}

/// A program whose submit link is on.
struct Linked {
    id: i64,
    slug: String,
    name: String,
    verified: bool,
    form_url: String,
}

async fn linked(c: &impl GenericClient, slug: &str) -> Res<Option<Linked>> {
    if slug.len() > 40 {
        return Ok(None);
    }
    Ok(c
        .query_opt("SELECT id, slug, name, verified, form_url FROM programs WHERE slug = $1 AND form_url <> ''", &[&slug])
        .await?
        .map(|r| Linked { id: r.get(0), slug: r.get(1), name: r.get(2), verified: r.get(3), form_url: r.get(4) }))
}

/// What the person typed, kept when the page has to be shown again.
#[derive(Deserialize, Default)]
pub struct Typed {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    project: String,
    #[serde(default)]
    from: String,
    #[serde(default)]
    to: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    repo_url: String,
    #[serde(default)]
    demo_url: String,
    #[serde(default)]
    description: String,
}

struct Choice {
    id: String,
    free: String,
    secs: i64,
}

#[derive(Template)]
#[template(path = "submit.html")]
struct SubmitPage {
    base: Base,
    app: String,
    slug: String,
    host: String,
    verified: bool,
    /// The program is already connected as an app, and sending also lets it send work in by itself.
    widens: bool,
    projects: Vec<Choice>,
    typed: Typed,
    error: Option<String>,
}

#[derive(Template)]
#[template(path = "submit_sent.html")]
struct SentPage {
    base: Base,
    app: String,
    title: String,
    /// It was sent before and is still waiting, so nothing typed just now was saved.
    waiting: bool,
    to: String,
}

#[derive(Template)]
#[template(path = "submit_off.html")]
struct OffPage {
    base: Base,
}

const TITLE: &str = "Send your project · Parallax";

/// Private pages: nothing on them is kept by a browser or a proxy.
fn private(mut res: Response) -> Response {
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

fn off(st: &St, ctx: &Ctx) -> Res<Response> {
    let mut res = render(&OffPage { base: Base::new(st, ctx, TITLE) })?;
    *res.status_mut() = StatusCode::NOT_FOUND;
    Ok(res)
}

/// The dates offered: the last 92 days, or from the program's `?from=` within them.
async fn days(st: &St, user_id: i64, from: Option<&str>) -> Res<(chrono_tz::Tz, NaiveDate, NaiveDate)> {
    let row = st.pool.get().await?.query_one("SELECT timezone FROM users WHERE id = $1", &[&user_id]).await?;
    let tz: chrono_tz::Tz = row.get::<_, &str>(0).parse().unwrap_or(chrono_tz::UTC);
    let today = local_day(tz, now());
    let first = today.checked_sub_days(Days::new(BACK_DAYS)).unwrap_or(today);
    let asked = from.and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());
    Ok((tz, asked.map_or(first, |d| d.clamp(first, today)), today))
}

/// The person's projects with the time each still has free for this program in these dates, the most first.
async fn choices(st: &St, program_id: i64, user_id: i64, from: &str, to: &str) -> Res<Vec<Choice>> {
    let (tz, offered_from, today) = days(st, user_id, None).await?;
    let date = |d: &str| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok();
    let range = time::range(tz, date(from).unwrap_or(offered_from), date(to).unwrap_or(today));
    let c = st.pool.get().await?;
    let ids: Vec<String> = c
        .query(
            concat!("SELECT id FROM ", canon_projects!(), " p WHERE NOT hidden ORDER BY last_seen DESC LIMIT $2"),
            &[&user_id, &PROJECTS_LISTED],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    let counted = time::counted(&**c, user_id, &ids, range).await?;
    let free = time::without(&counted, &time::taken(&**c, program_id, user_id, 0).await?);
    let mut by_project: HashMap<&str, Vec<super::Stretch>> = HashMap::new();
    for stretch in &free {
        by_project.entry(&stretch.project).or_default().push(stretch.clone());
    }
    let mut out: Vec<Choice> = ids
        .iter()
        .map(|id| {
            let secs = by_project.get(id.as_str()).map_or(0, |s| time::secs(s));
            let free = if secs < 60 { "no time free".to_string() } else { short(secs as f64) };
            Choice { id: id.clone(), free, secs }
        })
        .collect();
    // Stable, so projects with the same time stay newest first.
    out.sort_by_key(|c| std::cmp::Reverse(c.secs));
    Ok(out)
}

/// The page with its form, empty the first time and as typed after a refusal.
async fn form(st: &St, ctx: &Ctx, program: Linked, user_id: i64, mut typed: Typed, error: Option<String>) -> Res<Response> {
    let projects = choices(st, program.id, user_id, &typed.from, &typed.to).await?;
    if typed.project.is_empty() {
        typed.project = projects.first().filter(|p| p.secs >= 60).map(|p| p.id.clone()).unwrap_or_default();
    }
    let widens = st
        .pool
        .get()
        .await?
        .query_opt(
            "SELECT 1 FROM app_grants WHERE user_id = $1 AND program_id = $2 AND revoked_at IS NULL AND expires_at > now()
               AND token_hash IS NOT NULL AND redirect_uri <> $3 AND NOT ('review' = ANY(scopes))",
            &[&user_id, &program.id, &connections::SUBMIT_LINK],
        )
        .await?
        .is_some();
    let status = if error.is_some() { StatusCode::UNPROCESSABLE_ENTITY } else { StatusCode::OK };
    let mut res = render(&SubmitPage {
        base: Base::new(st, ctx, TITLE),
        host: crate::api::connect::host_of(&program.form_url),
        app: program.name,
        slug: program.slug,
        verified: program.verified,
        widens,
        projects,
        typed,
        error,
    })?;
    *res.status_mut() = status;
    Ok(private(res))
}

#[derive(Deserialize)]
pub struct Opening {
    from: Option<String>,
}

/// `GET /submit/{program}`. A link that is off says so before asking anyone to sign in.
pub async fn page(
    State(st): State<St>,
    ctx: Ctx,
    MaybeSignedIn(s): MaybeSignedIn,
    Path(slug): Path<String>,
    Query(q): Query<Opening>,
) -> Res<Response> {
    let Some(program) = linked(&**st.pool.get().await?, &slug).await? else { return off(&st, &ctx) };
    let asked = q.from.as_deref().filter(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok());
    let Some(s) = s else {
        let from = asked.map(|d| format!("?from={}", urlenc(d))).unwrap_or_default();
        let here = format!("/submit/{}{from}", program.slug);
        return Ok(Redirect::to(&format!("/auth/login?next={}", urlenc(&here))).into_response());
    };
    limits::check(&st, Bucket::Connect, &s.user.id.to_string())?;
    let (_, from, to) = days(&st, s.user.id, asked).await?;
    let typed = Typed { from: from.to_string(), to: to.to_string(), ..Typed::default() };
    form(&st, &ctx, program, s.user.id, typed, None).await
}

/// One id for each project, so sending it again is a new round of the same submission until one is approved.
async fn external_id(st: &St, program_id: i64, user_id: i64, project: &str) -> Res<String> {
    let short_hash: String = hash(project).chars().take(16).collect();
    let base = format!("{LINK_ID}{user_id}-{short_hash}");
    let row = st
        .pool
        .get()
        .await?
        .query_one(
            "SELECT count(*), (array_agg(external_id ORDER BY id DESC))[1], (array_agg(status ORDER BY id DESC))[1]
             FROM submissions WHERE program_id = $1 AND user_id = $2 AND (external_id = $3 OR starts_with(external_id, $3 || '-'))",
            &[&program_id, &user_id, &base],
        )
        .await?;
    let sent: i64 = row.get(0);
    Ok(match (row.get::<_, Option<String>>(1), row.get::<_, Option<String>>(2).as_deref()) {
        (Some(_), Some("approved")) => format!("{base}-{}", sent + 1),
        (Some(last), _) => last,
        _ => base,
    })
}

/// The form's address filled with what this submission holds.
async fn filled(st: &St, program: &Linked, external_id: &str) -> Res<(String, String)> {
    let r = st
        .pool
        .get()
        .await?
        .query_one(
            "SELECT s.id, s.title, s.description, s.repo_url, s.demo_url, s.projects, s.claimed_secs, u.username
             FROM submissions s JOIN users u ON u.id = s.user_id WHERE s.program_id = $1 AND s.external_id = $2",
            &[&program.id, &external_id],
        )
        .await?;
    let id: i64 = r.get(0);
    let title: String = r.get(1);
    let to = fill(&program.form_url, |name| match name {
        "hours" => format!("{:.2}", r.get::<_, i64>(6) as f64 / 3600.0),
        "review_url" => format!("{}/review/{}/s/{id}", st.config.public_url, program.slug),
        "submission_id" => id.to_string(),
        "project" => r.get::<_, Vec<String>>(5).join(", "),
        "title" => title.clone(),
        "repo_url" => r.get(3),
        "demo_url" => r.get(4),
        "description" => r.get(2),
        "username" => r.get(7),
        _ => String::new(),
    });
    Ok((title, to))
}

fn sent(st: &St, ctx: &Ctx, app: String, title: String, waiting: bool, to: String) -> Res<Response> {
    Ok(private(render(&SentPage { base: Base::new(st, ctx, TITLE), app, title, waiting, to })?))
}

/// What to tell the person about a refusal, in their words rather than the program's.
fn why(body: &Value, app: &str) -> String {
    match body["code"].as_str() {
        Some("no_time") => "There's no counted time left to send for this project in these dates.".into(),
        Some("banned") => format!("You can't send work to {app}."),
        Some("not_connected") => "Your account can't send work right now.".into(),
        _ => body["error"].as_str().unwrap_or("That didn't work. Try again.").to_string(),
    }
}

/// `POST /submit/{program}`: the person sends their project in.
pub async fn send(
    State(st): State<St>,
    ctx: Ctx,
    SignedIn(s): SignedIn,
    Path(slug): Path<String>,
    Form(typed): Form<Typed>,
) -> Res<Response> {
    s.check_csrf(&typed.csrf)?;
    limits::check(&st, Bucket::Connect, &s.user.id.to_string())?;
    let Some(program) = linked(&**st.pool.get().await?, &slug).await? else { return off(&st, &ctx) };
    let project = clean(&typed.project, 200);
    let known = st
        .pool
        .get()
        .await?
        .query_opt(concat!("SELECT repo_url FROM ", canon_projects!(), " p WHERE id = $2 AND NOT hidden"), &[&s.user.id, &project])
        .await?;
    let Some(known) = known else {
        return form(&st, &ctx, program, s.user.id, typed, Some("Choose a project.".into())).await;
    };
    // Left empty, the project's own name and public repository stand in.
    let repo: Option<String> = known.get(0);
    let title = Some(typed.title.trim()).filter(|t| !t.is_empty()).unwrap_or(&project).to_string();
    let repo_url = Some(typed.repo_url.trim()).filter(|r| !r.is_empty()).map(String::from).or(repo).unwrap_or_default();
    let external_id = external_id(&st, program.id, s.user.id, &project).await?;
    let checked = api::check(In {
        external_id: external_id.clone(),
        participant: json!(s.user.id),
        title: title.chars().take(super::TITLE_MAX).collect(),
        description: typed.description.clone(),
        repo_url,
        demo_url: typed.demo_url.clone(),
        projects: vec![project],
        from: typed.from.clone(),
        to: typed.to.clone(),
        claimed_secs: None,
    });
    let sending = match checked {
        Ok((_, sending)) => sending,
        Err(e) => {
            let message = why(&e.body, &program.name);
            return form(&st, &ctx, program, s.user.id, typed, Some(message)).await;
        }
    };
    let key = Key {
        id: 0,
        program_id: program.id,
        program: program.slug.clone(),
        prefix: String::new(),
        verified: program.verified,
    };
    match api::submit(&st, &key, s.user.id, &sending, true).await {
        Ok((id, repeat)) => {
            if !repeat {
                // The submission is in; checks that fail here are run again by the background tick.
                if let Err(e) = run::run(&st, id).await {
                    tracing::warn!(id, error = %e.body, "submission checks failed");
                }
            }
            let (title, to) = filled(&st, &program, &external_id).await?;
            sent(&st, &ctx, program.name, title, false, to)
        }
        // Still waiting from before, with other words: the form gets that one.
        Err(e) if e.body["code"] == "busy" => {
            let held = st
                .pool
                .get()
                .await?
                .query_opt("SELECT 1 FROM submissions WHERE program_id = $1 AND external_id = $2", &[&program.id, &external_id])
                .await?;
            if held.is_none() {
                let message = why(&e.body, &program.name);
                return form(&st, &ctx, program, s.user.id, typed, Some(message)).await;
            }
            let (title, to) = filled(&st, &program, &external_id).await?;
            sent(&st, &ctx, program.name, title, true, to)
        }
        Err(e) if e.status.is_server_error() => Err(e),
        Err(e) => {
            let message = why(&e.body, &program.name);
            form(&st, &ctx, program, s.user.id, typed, Some(message)).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_addresses() {
        let ok = "https://forms.example.com/f?prefill_Hours={hours}&prefill_Review={review_url}";
        assert_eq!(check_form_url(ok).unwrap(), ok);
        assert_eq!(check_form_url("  ").unwrap(), "");
        assert!(check_form_url("http://localhost:3000/f?h={hours}").is_ok());
        for bad in [
            "http://forms.example.com/f",
            "https://192.168.1.1/f",
            "https://forms.example.com/{hours}",
            "https://{username}.example.com/f",
            "https://forms.example.com/f#x",
            "https://forms.example.com/f?a={email}",
            "https://forms.example.com/f?a={hours",
            "https://forms.example.com/f?a=hours}",
            "javascript:alert(1)",
        ] {
            assert!(check_form_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn filling_reads_names_once_and_encodes_what_goes_in() {
        let out = fill("https://f.example.com/?t={title}&h={hours}", |name| match name {
            "title" => "a&b={hours} #1".into(),
            _ => "2.50".into(),
        });
        assert_eq!(out, "https://f.example.com/?t=a%26b%3D%7Bhours%7D%20%231&h=2.50");
    }
}

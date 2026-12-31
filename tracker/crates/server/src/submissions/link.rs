//! A program's submit link, `/submit/{slug}`. Its own form sends a person here; they sign in, tick projects and dates,
//! allow the program to read them, and land back on that form with their id, hours and a signed claim. It needs no app,
//! no key and no code on the program's side.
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

use super::{claims, data, refuse, time};
use crate::aliases::canon_projects;
use crate::auth::{MaybeSignedIn, SignedIn};
use crate::credit::local_day;
use crate::limits::{self, Bucket};
use crate::util::{clean, hash, now, short, urlenc, Res};
use crate::web::{render, Base, Ctx};
use crate::windows::{self, Window};
use crate::{audit, connections, outbound, programs, St};

/// Starts the `external_ref` of a claim made here, so a program's own claims can't take one.
pub(super) const REF: &str = "link-";
const FORM_URL_MAX: usize = 2000;
/// The names a program can put in its form's address, each replaced by that part of the claim.
const PLACEHOLDERS: [&str; 7] = ["hours", "claim_id", "user_id", "username", "project", "from", "to"];
/// The first day offered is this many before today.
const BACK_DAYS: u64 = 91;
const PROJECTS_LISTED: i64 = 30;

const TITLE: &str = "Send your project · Parallax";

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

/// What the person ticked, kept when the page has to be shown again. The projects are the `pick…` fields.
#[derive(Deserialize, Default)]
pub struct Typed {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    from: String,
    #[serde(default)]
    to: String,
    #[serde(flatten)]
    rest: HashMap<String, String>,
}

impl Typed {
    fn projects(&self) -> Vec<String> {
        let mut picked: Vec<String> =
            self.rest.iter().filter(|(k, _)| k.starts_with("pick")).map(|(_, v)| clean(v, 200)).filter(|v| !v.is_empty()).collect();
        picked.sort();
        picked.dedup();
        picked
    }
}

struct Choice {
    id: String,
    time: String,
    secs: i64,
    ticked: bool,
}

#[derive(Template)]
#[template(path = "submit.html")]
struct SubmitPage {
    base: Base,
    app: String,
    slug: String,
    host: String,
    verified: bool,
    projects: Vec<Choice>,
    from: String,
    to: String,
    error: Option<String>,
}

#[derive(Template)]
#[template(path = "submit_sent.html")]
struct SentPage {
    base: Base,
    app: String,
    hours: String,
    /// Picture requests about these dates that are still open. With any, the person goes on when they choose.
    open: i64,
    to: String,
}

#[derive(Template)]
#[template(path = "submit_off.html")]
struct OffPage {
    base: Base,
}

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

/// The person's projects with their counted time in these dates, the most first.
async fn choices(st: &St, user_id: i64, typed: &Typed) -> Res<Vec<Choice>> {
    let (tz, offered_from, today) = days(st, user_id, None).await?;
    let date = |d: &str| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok();
    let range = time::range(tz, date(&typed.from).unwrap_or(offered_from), date(&typed.to).unwrap_or(today));
    let picked = typed.projects();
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
    let mut by_project: HashMap<&str, Vec<super::Stretch>> = HashMap::new();
    for stretch in &counted {
        by_project.entry(&stretch.project).or_default().push(stretch.clone());
    }
    let mut out: Vec<Choice> = ids
        .iter()
        .map(|id| {
            let secs = by_project.get(id.as_str()).map_or(0, |s| time::secs(s));
            let time = if secs < 60 { "no time".to_string() } else { short(secs as f64) };
            Choice { id: id.clone(), time, secs, ticked: picked.contains(id) }
        })
        .collect();
    // Stable, so projects with the same time stay newest first.
    out.sort_by_key(|c| std::cmp::Reverse(c.secs));
    Ok(out)
}

/// The page with its form, empty the first time and as ticked after a refusal.
async fn form(st: &St, ctx: &Ctx, program: Linked, user_id: i64, typed: Typed, error: Option<String>) -> Res<Response> {
    let projects = choices(st, user_id, &typed).await?;
    let status = if error.is_some() { StatusCode::UNPROCESSABLE_ENTITY } else { StatusCode::OK };
    let mut res = render(&SubmitPage {
        base: Base::new(st, ctx, TITLE),
        host: crate::api::connect::host_of(&program.form_url),
        app: program.name,
        slug: program.slug,
        verified: program.verified,
        projects,
        from: typed.from,
        to: typed.to,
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

/// The projects and dates ticked, or what to tell the person.
async fn chosen(st: &St, user_id: i64, typed: &Typed) -> Res<Result<(chrono_tz::Tz, Window), &'static str>> {
    let (tz, _, today) = days(st, user_id, None).await?;
    let date = |d: &str| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok();
    let projects = typed.projects();
    let (Some(start), Some(end)) = (date(&typed.from), date(&typed.to)) else { return Ok(Err("Choose both dates.")) };
    if projects.is_empty() || projects.len() > windows::PROJECTS_MAX {
        return Ok(Err("Tick the projects you want to send."));
    }
    if start > end || end > today || (end - start).num_days() >= windows::DAYS_MAX {
        return Ok(Err("The dates must be in order, not later than today and at most a year apart."));
    }
    let known: i64 = st
        .pool
        .get()
        .await?
        .query_one(concat!("SELECT count(*) FROM ", canon_projects!(), " p WHERE id = ANY($2) AND NOT hidden"), &[&user_id, &projects])
        .await?
        .get(0);
    if known != projects.len() as i64 {
        return Ok(Err("Some of these projects are not on your list."));
    }
    Ok(Ok((tz, Window { projects, start, end })))
}

/// The claim for what was just allowed, made once for the same record, and how many seconds it holds. `None` with no
/// counted time to send.
async fn allow(st: &St, program: &Linked, user_id: i64, username: &str, tz: chrono_tz::Tz, w: &Window) -> Res<Option<(i64, i64)>> {
    let range = time::range(tz, w.start, w.end);
    let settled = data::settled(st, user_id, range.1).await?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // One at a time for a person, so two presses make one claim.
    tx.query_one("SELECT id FROM users WHERE id = $1 FOR NO KEY UPDATE", &[&user_id]).await?;
    let stretches = time::counted(&*tx, user_id, &w.projects, range).await?;
    let secs = time::secs(&stretches);
    if secs < 60 {
        return Ok(None);
    }
    connections::link_review(&tx, program.id, &program.slug, user_id).await?;
    let grant = connections::allowed(&tx, program.id, user_id).await?.map(|a| a.grant).ok_or_else(|| refuse("Your account can't send work right now."))?;
    if !windows::load(&tx, grant, user_id).await?.contains(w) {
        windows::add(&tx, grant, w).await?;
        let detail = json!({ "program": program.slug, "scopes": ["review"], "window": w, "via": connections::SUBMIT_LINK });
        audit::log(&tx, Some(user_id), "app.connect", Some(user_id), detail).await?;
    }
    let spans: Vec<Value> = stretches.iter().map(|s| json!([s.start, s.end, s.project])).collect();
    let request = hash(&serde_json::to_string(&json!([w.projects, w.start.to_string(), w.end.to_string(), spans]))?);
    let external_ref = format!("{REF}{}", request.chars().take(24).collect::<String>());
    let held = tx
        .query_opt(
            "SELECT id FROM claims WHERE program_id = $1 AND user_id = $2 AND external_ref = $3",
            &[&program.id, &user_id, &external_ref],
        )
        .await?;
    let id = match held {
        Some(r) => r.get(0),
        None => {
            let asked = claims::Asked {
                program_id: program.id,
                program: &program.slug,
                user_id,
                username,
                tz,
                range,
                from: w.start,
                to: w.end,
                projects: &w.projects,
                stretches: &stretches,
                external_ref: &external_ref,
                request_hash: &request,
                claimed_secs: None,
                settled,
            };
            claims::freeze_asked(st, &tx, &asked).await?
        }
    };
    programs::changed(&tx, &program.slug, Some(user_id), "participant", "Sent through the submit link", None).await?;
    tx.commit().await?;
    Ok(Some((id, secs)))
}

/// `POST /submit/{program}`: the person allows it and goes on to the program's form.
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
    let (tz, window) = match chosen(&st, s.user.id, &typed).await? {
        Ok(chosen) => chosen,
        Err(why) => return form(&st, &ctx, program, s.user.id, typed, Some(why.into())).await,
    };
    let Some((claim, secs)) = allow(&st, &program, s.user.id, &s.user.username, tz, &window).await? else {
        let why = "There's no counted time to send for these projects in these dates.".to_string();
        return form(&st, &ctx, program, s.user.id, typed, Some(why)).await;
    };
    let to = fill(&program.form_url, |name| match name {
        "hours" => format!("{:.2}", secs as f64 / 3600.0),
        "claim_id" => claim.to_string(),
        "user_id" => s.user.id.to_string(),
        "username" => s.user.username.clone(),
        "project" => window.projects.join(", "),
        "from" => window.start.to_string(),
        "to" => window.end.to_string(),
        _ => String::new(),
    });
    let range = time::range(tz, window.start, window.end);
    let open: i64 = st
        .pool
        .get()
        .await?
        .query_one(
            "SELECT count(*) FROM proof_requests WHERE user_id = $1 AND sent_at IS NULL AND purged_at IS NULL
               AND due_ts > $2 AND start_ts < $4 AND end_ts > $3",
            &[&s.user.id, &now(), &range.0, &range.1],
        )
        .await?
        .get(0);
    let page = SentPage { base: Base::new(&st, &ctx, TITLE), app: program.name, hours: short(secs as f64), open, to };
    Ok(private(render(&page)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_addresses() {
        let ok = "https://forms.example.com/f?prefill_Hours={hours}&prefill_Review={claim_id}";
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

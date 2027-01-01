//! Public profile and project JSON for the site's profile page. The visibility rule and the
//! tables are the ones the signed-in dashboard reads (`web/pages.rs`, `api/stats.rs`).
//! Hidden projects fold into one "Private projects" row for visitors.

use std::collections::{BTreeMap, HashSet};

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use chrono::{DateTime, Days, NaiveDate, Utc};
use parallax_core::union;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::aliases::{self, canon_projects};
use crate::api::app::reply;
use crate::api::labels::{self, Label};
use crate::api::sharing::{self, Shows};
use crate::api::stats::{languages, load_spans, user_by_name};
use crate::auth::User;
use crate::credit::{day_start, local_day};
use crate::live;
use crate::streak;
use crate::util::{err, now, Res};
use crate::web::pages::{tool_name, total_since, user_days};
use crate::web::Ctx;
use crate::St;

/// The profile shows at most this many rows per list.
const ROWS: usize = 12;

#[derive(Deserialize)]
pub struct UserQuery {
    pub username: String,
}

#[derive(Deserialize)]
pub struct ProjectQuery {
    pub username: String,
    pub name: String,
}

#[derive(Serialize)]
pub struct PublicUser {
    username: String,
    display_name: Option<String>,
    timezone: String,
}

#[derive(Serialize)]
pub struct DayTotal {
    date: String,
    counted_s: i64,
    agent_s: i64,
}

#[derive(Serialize)]
pub struct Totals {
    counted_s: i64,
    agent_s: i64,
}

#[derive(Serialize)]
pub struct NamedTotal {
    name: String,
    seconds: i64,
}

#[derive(Serialize)]
pub struct ToolPrompts {
    id: String,
    name: String,
    prompts: i64,
}

/// A project's row, with what the owner said about it where that may be shown.
#[derive(Serialize)]
pub struct ProjectTotal {
    name: String,
    seconds: i64,
    #[serde(flatten)]
    label: Said,
}

#[derive(Serialize, Default)]
pub struct Said {
    #[serde(skip_serializing_if = "String::is_empty")]
    color: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    description: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tags: Vec<String>,
}

/// The colour goes wherever the project is named; the description and tags only if `details`.
fn said(label: Option<Label>, details: bool) -> Said {
    let Some(label) = label else { return Said::default() };
    if details {
        Said { color: label.color, description: label.description, tags: label.tags }
    } else {
        Said { color: label.color, ..Said::default() }
    }
}

/// Whether others see the descriptions and tags.
async fn details_on(st: &St, user_id: i64) -> Res<bool> {
    let c = st.pool.get().await?;
    Ok(c.query_one("SELECT profile_project_details FROM users WHERE id = $1", &[&user_id]).await?.get(0))
}

#[derive(Serialize)]
pub struct ClassTotal {
    id: &'static str,
    seconds: i64,
}

#[derive(Serialize)]
pub struct PublicProfile {
    user: PublicUser,
    /// What the owner shows. The owner themself is sent everything but the AI tools they left off.
    shows: Shows,
    links: Vec<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ai_tools: Option<Vec<ToolPrompts>>,
    /// Null if the owner doesn't show it.
    streak_days: Option<u32>,
    all_time_counted_s: i64,
    today: DayTotal,
    week: Totals,
    days: Vec<DayTotal>,
    projects: Vec<ProjectTotal>,
    classes: Vec<ClassTotal>,
    languages: Vec<NamedTotal>,
}

#[derive(Serialize)]
pub struct PublicProject {
    name: String,
    #[serde(flatten)]
    label: Said,
    first_seen: Option<String>,
    last_seen: Option<String>,
    days: Vec<DayTotal>,
    classes: Vec<ClassTotal>,
    languages: Vec<NamedTotal>,
}

fn secs(v: f64) -> i64 {
    v.round() as i64
}

/// Same class ids as the signed-in dashboard. Anything unknown is "other".
fn class_id(class: &str) -> &'static str {
    match class {
        "interaction" => "interaction",
        "docs" => "docs",
        "typing" => "typing",
        "reading" => "reading",
        "editing" => "editing",
        "testing" => "testing",
        "terminal" => "terminal",
        "bridge" => "bridge",
        "trip" => "trip",
        _ => "other",
    }
}

/// Largest first, zeros dropped, cut to the profile's row count.
fn class_list(m: BTreeMap<&'static str, f64>) -> Vec<ClassTotal> {
    let mut v: Vec<(&'static str, f64)> = m.into_iter().filter(|r| r.1 > 0.0).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.into_iter().take(ROWS).map(|(id, s)| ClassTotal { id, seconds: secs(s) }).collect()
}

/// Largest first, zeros dropped, cut to the profile's row count.
fn named(list: Vec<(String, f64)>) -> Vec<NamedTotal> {
    let mut v: Vec<(String, f64)> = list.into_iter().filter(|r| r.1 > 0.0).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.into_iter().take(ROWS).map(|(name, s)| NamedTotal { name, seconds: secs(s) }).collect()
}

/// The 30 local days ending today, oldest first.
fn last_30(today: NaiveDate) -> Vec<NaiveDate> {
    (0..30).rev().filter_map(|i| today.checked_sub_days(Days::new(i))).collect()
}

fn day_total(d: NaiveDate, per_day: &BTreeMap<NaiveDate, (f64, f64)>) -> DayTotal {
    let (counted, agent) = per_day.get(&d).copied().unwrap_or_default();
    DayTotal { date: d.to_string(), counted_s: secs(counted), agent_s: secs(agent) }
}

fn stamp(t: f64) -> Option<String> {
    DateTime::<Utc>::from_timestamp(t as i64, 0).map(|d| d.to_rfc3339())
}

/// A private user is 404 unless the viewer is that user.
async fn visible_user(st: &St, ctx: &Ctx, username: &str) -> Res<(User, bool)> {
    let not_found = || err(StatusCode::NOT_FOUND, "no such user");
    let u = user_by_name(st, username).await?.ok_or_else(not_found)?;
    let own = ctx.session.as_ref().is_some_and(|s| s.user.id == u.id);
    if !u.is_public && !own {
        return Err(not_found());
    }
    Ok((u, own))
}

async fn profile_body(st: &St, ctx: &Ctx, username: &str) -> Res<PublicProfile> {
    let (u, own) = visible_user(st, ctx, username).await?;
    let tz = u.tz();
    let today = local_day(tz, now());
    let first = today.checked_sub_days(Days::new(29)).unwrap_or(today);
    let hidden: HashSet<String> = if own { HashSet::new() } else { sharing::unnamed(st, u.id).await? };
    let shows = sharing::shows(&st.pool.get().await?, u.id).await?;
    let seen = if own { sharing::ALL } else { shows };

    let mut per_day: BTreeMap<NaiveDate, (f64, f64)> = BTreeMap::new();
    let mut projects: BTreeMap<String, f64> = BTreeMap::new();
    let mut classes: BTreeMap<&'static str, f64> = BTreeMap::new();
    for r in user_days(st, u.id, first).await?.iter().filter(|r| r.day <= today) {
        let e = per_day.entry(r.day).or_default();
        if r.class == "agent" {
            e.1 += r.seconds;
            continue;
        }
        e.0 += r.seconds;
        let label = if r.project.is_empty() {
            "Other".to_string()
        } else if hidden.contains(&r.project) {
            "Private projects".to_string()
        } else {
            r.project.clone()
        };
        *projects.entry(label).or_default() += r.seconds;
        *classes.entry(class_id(&r.class)).or_default() += r.seconds;
    }

    let week_rows = live::week(st, u.id, today).await?;
    let week = Totals {
        counted_s: secs(week_rows.iter().map(|d| d.1).sum()),
        agent_s: secs(week_rows.iter().map(|d| d.2).sum()),
    };
    let all_time = total_since(st, u.id, None).await?;
    let streak_days = {
        let c = st.pool.get().await?;
        streak::current(&c, u.id, today).await?
    };

    let (lo, hi) = (day_start(tz, first), now() + 60.0);
    let spans = load_spans(st, u.id, lo, hi).await?;
    let credited = union(spans.iter().map(|sp| (sp.start, sp.end)).collect());
    let langs = languages(st, u.id, &credited, lo, hi).await?;

    let c = st.pool.get().await?;
    let links = sharing::shown_links(&c, u.id).await?;
    let ai_tools = match shows.ai_tools {
        false => None,
        true => Some(
            c.query(
                "SELECT harness, sum(prompts)::int8 FROM user_tool_days WHERE user_id = $1 AND day >= $2 AND day <= $3
                 GROUP BY harness ORDER BY 2 DESC, harness",
                &[&u.id, &first, &today],
            )
            .await?
            .iter()
            .map(|r| {
                let id: String = r.get(0);
                ToolPrompts { name: tool_name(&id), prompts: r.get(1), id }
            })
            .collect(),
        ),
    };
    drop(c);
    let details = own || details_on(st, u.id).await?;
    let mut labels = labels::load(&st.pool.get().await?, u.id).await?;
    let projects = named(projects.into_iter().collect())
        .into_iter()
        .map(|p| {
            // The folded rows are not projects.
            let label = labels.remove(&p.name).filter(|_| !hidden.contains(&p.name));
            ProjectTotal { name: p.name, seconds: p.seconds, label: said(label, details) }
        })
        .collect();

    Ok(PublicProfile {
        user: PublicUser { username: u.username.clone(), display_name: u.display_name.clone(), timezone: tz.name().to_string() },
        shows,
        links,
        ai_tools,
        streak_days: seen.streak.then_some(streak_days),
        all_time_counted_s: secs(all_time),
        today: day_total(today, &per_day),
        week,
        days: last_30(today).into_iter().filter(|_| seen.activity).map(|d| day_total(d, &per_day)).collect(),
        projects: if seen.projects { projects } else { Vec::new() },
        classes: class_list(classes),
        languages: if seen.languages { named(langs) } else { Vec::new() },
    })
}

async fn project_body(st: &St, ctx: &Ctx, q: ProjectQuery) -> Res<PublicProject> {
    let not_found = || err(StatusCode::NOT_FOUND, "no such project");
    let (u, own) = visible_user(st, ctx, &q.username).await?;
    let tz = u.tz();
    let today = local_day(tz, now());
    let month_ago = today.checked_sub_days(Days::new(29)).unwrap_or(today);

    let c = st.pool.get().await?;
    let map = aliases::map(&c, u.id).await?;
    let project = aliases::canonical(&map, &q.name).to_string();
    let row = c
        .query_opt(&format!("SELECT hidden, first_seen, last_seen FROM {} p WHERE p.id = $2", canon_projects!()), &[&u.id, &project])
        .await?
        .ok_or_else(not_found)?;
    let (hidden, first_seen, last_seen): (bool, f64, f64) = (row.get(0), row.get(1), row.get(2));
    let seen = if own { sharing::ALL } else { sharing::shows(&c, u.id).await? };
    if (hidden || !seen.projects) && !own {
        return Err(not_found());
    }

    let mut per_day: BTreeMap<NaiveDate, (f64, f64)> = BTreeMap::new();
    let mut classes: BTreeMap<&'static str, f64> = BTreeMap::new();
    for r in c
        .query(
            "SELECT day, class, sum(seconds)::float8 FROM user_days WHERE user_id = $1 AND project = $2 AND day >= $3 AND day <= $4 GROUP BY day, class",
            &[&u.id, &project, &month_ago, &today],
        )
        .await?
    {
        let (day, class, v): (NaiveDate, String, f64) = (r.get(0), r.get(1), r.get(2));
        let e = per_day.entry(day).or_default();
        if class == "agent" {
            e.1 += v;
        } else {
            e.0 += v;
            *classes.entry(class_id(&class)).or_default() += v;
        }
    }
    drop(c);

    let (lo, hi) = (day_start(tz, month_ago), now() + 60.0);
    let spans = load_spans(st, u.id, lo, hi).await?;
    let credited = union(spans.iter().filter(|sp| sp.project.as_deref() == Some(project.as_str())).map(|sp| (sp.start, sp.end)).collect());
    let langs = languages(st, u.id, &credited, lo, hi).await?;

    let details = own || details_on(st, u.id).await?;
    let label = labels::load(&st.pool.get().await?, u.id).await?.remove(&project);

    Ok(PublicProject {
        label: said(label, details),
        // Others see the day only: a time to the second says when this person was at work.
        first_seen: stamp(if own { first_seen } else { (first_seen / 86_400.0).floor() * 86_400.0 }),
        last_seen: stamp(if own { last_seen } else { (last_seen / 86_400.0).floor() * 86_400.0 }),
        days: last_30(today).into_iter().filter(|_| seen.activity).map(|d| day_total(d, &per_day)).collect(),
        classes: class_list(classes),
        languages: if seen.languages { named(langs) } else { Vec::new() },
        name: project,
    })
}

/// Errors stay JSON: returned as an `AppError`, `web::layer` would swap them for the HTML error page.
pub async fn profile(State(st): State<St>, ctx: Ctx, Query(q): Query<UserQuery>) -> Response {
    reply(profile_body(&st, &ctx, &q.username).await)
}

pub async fn project(State(st): State<St>, ctx: Ctx, Query(q): Query<ProjectQuery>) -> Response {
    reply(project_body(&st, &ctx, q).await)
}

//! What the public profile shows, and the links on it. Only the person themself reads or changes it here; every route
//! that gives out public figures asks `shows`.

use std::collections::HashSet;

use anyhow::Result;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use deadpool_postgres::GenericClient;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::app::{reply, signed};
use super::labels::plain;
use crate::auth::{MaybeSignedIn, Session};
use crate::util::{err, Res};
use crate::St;

const MAX_LINKS: usize = 5;
const LABEL_MAX: usize = 40;
const URL_MAX: usize = 200;

#[derive(Clone, Copy, Serialize)]
pub struct Shows {
    pub projects: bool,
    pub languages: bool,
    pub activity: bool,
    pub streak: bool,
    pub ai_tools: bool,
}

pub const ALL: Shows = Shows { projects: true, languages: true, activity: true, streak: true, ai_tools: true };

/// The person's own switches. Being public at all is `users.is_public`, which is asked before this.
pub async fn shows(c: &impl GenericClient, user_id: i64) -> Result<Shows> {
    let r = c
        .query_one(
            "SELECT profile_projects, profile_languages, profile_activity, profile_streak, show_ai_tools FROM users WHERE id = $1",
            &[&user_id],
        )
        .await?;
    Ok(Shows { projects: r.get(0), languages: r.get(1), activity: r.get(2), streak: r.get(3), ai_tools: r.get(4) })
}

/// The project names a stranger is not told: the hidden ones, or every one if the profile shows no projects.
pub async fn unnamed(st: &St, user_id: i64) -> Res<HashSet<String>> {
    let c = st.pool.get().await?;
    let rows = c
        .query(
            "SELECT p.id FROM projects p JOIN users u ON u.id = p.user_id WHERE p.user_id = $1 AND (p.hidden OR NOT u.profile_projects)",
            &[&user_id],
        )
        .await?;
    Ok(rows.iter().map(|r| r.get(0)).collect())
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Link {
    #[serde(default)]
    pub label: String,
    pub url: String,
}

/// A web address as it may be linked to: `https` to a domain name, with no user name or password in it.
fn address(given: &str) -> Option<reqwest::Url> {
    let url = reqwest::Url::parse(given.trim()).ok()?;
    let named = url.domain().is_some_and(|d| d.trim_end_matches('.').contains('.'));
    (url.scheme() == "https" && named && url.username().is_empty() && url.password().is_none() && url.as_str().len() <= URL_MAX)
        .then_some(url)
}

fn links(given: &[Link]) -> Res<Vec<Link>> {
    let bad = |message: &str| err(StatusCode::BAD_REQUEST, message);
    if given.len() > MAX_LINKS {
        return Err(bad("Add up to 5 links."));
    }
    given
        .iter()
        .map(|link| {
            let url = address(&link.url).ok_or_else(|| bad("Links must be https addresses of at most 200 characters."))?;
            let label = plain(&link.label);
            if label.chars().count() > LABEL_MAX {
                return Err(bad("Keep each link's label to 40 characters."));
            }
            Ok(Link { label, url: url.into() })
        })
        .collect()
}

/// The stored links with the host each goes to, which the page shows beside the label.
pub async fn shown_links(c: &impl GenericClient, user_id: i64) -> Result<Vec<Value>> {
    let stored: Value = c.query_one("SELECT profile_links FROM users WHERE id = $1", &[&user_id]).await?.get(0);
    let stored: Vec<Link> = serde_json::from_value(stored)?;
    Ok(stored
        .iter()
        .filter_map(|l| address(&l.url).map(|url| json!({ "label": l.label, "url": l.url, "host": url.host_str() })))
        .collect())
}

async fn read(st: &St, user_id: i64) -> Res<Value> {
    let c = st.pool.get().await?;
    let details: bool = c.query_one("SELECT profile_project_details FROM users WHERE id = $1", &[&user_id]).await?.get(0);
    let mut out = serde_json::to_value(shows(&c, user_id).await?)?;
    out["project_details"] = json!(details);
    out["links"] = json!(shown_links(&c, user_id).await?);
    Ok(out)
}

async fn get_body(st: &St, s: Option<Session>) -> Res<Value> {
    read(st, signed(s)?.user.id).await
}

pub async fn get(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(get_body(&st, s).await)
}

/// A switch left out keeps what it was. `links` replaces the whole list.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SharingRequest {
    #[serde(default)]
    project_details: Option<bool>,
    #[serde(default)]
    projects: Option<bool>,
    #[serde(default)]
    languages: Option<bool>,
    #[serde(default)]
    activity: Option<bool>,
    #[serde(default)]
    streak: Option<bool>,
    #[serde(default)]
    ai_tools: Option<bool>,
    #[serde(default)]
    links: Option<Vec<Link>>,
    csrf: String,
}

async fn set_body(st: &St, s: Option<Session>, req: SharingRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let links = match &req.links {
        Some(given) => Some(serde_json::to_value(links(given)?)?),
        None => None,
    };
    st.pool
        .get()
        .await?
        .execute(
            "UPDATE users SET profile_project_details = COALESCE($2, profile_project_details),
                profile_projects = COALESCE($3, profile_projects), profile_languages = COALESCE($4, profile_languages),
                profile_activity = COALESCE($5, profile_activity), profile_streak = COALESCE($6, profile_streak),
                show_ai_tools = COALESCE($7, show_ai_tools), profile_links = COALESCE($8, profile_links)
             WHERE id = $1",
            &[&s.user.id, &req.project_details, &req.projects, &req.languages, &req.activity, &req.streak, &req.ai_tools, &links],
        )
        .await?;
    // The language boards are kept, and one of these switches takes a person off them.
    st.boards.invalidate().await;
    read(st, s.user.id).await
}

pub async fn set(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<SharingRequest>) -> Response {
    reply(set_body(&st, s, req).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_addresses_of_domain_names_are_linked() {
        assert_eq!(address(" https://example.com/me ").map(String::from).as_deref(), Some("https://example.com/me"));
        for bad in ["http://example.com", "javascript:alert(1)", "https://a:b@example.com", "https://127.0.0.1/", "https://[::1]/",
            "https://localhost/", "//example.com", "example.com"] {
            assert!(address(bad).is_none(), "{bad}");
        }
        assert!(address(&format!("https://example.com/{}", "a".repeat(200))).is_none());
    }
}

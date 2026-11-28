//! Dashboard-only project organization. Archive never controls public visibility or credit.
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use chrono::Days;
use serde::{Deserialize, Serialize};

use super::app::{reply, signed};
use crate::aliases::{self, canon_projects};
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::local_day;
use crate::util::{err, now, Res};
use crate::St;

/// Use stored repository metadata only. Never expose credentials in the dashboard.
pub(crate) fn safe_repo_url(value: Option<String>) -> Option<String> {
    let url = reqwest::Url::parse(&value?).ok()?;
    (url.scheme() == "https" && url.host_str().is_some() && url.username().is_empty()
        && url.password().is_none() && url.query().is_none() && url.fragment().is_none()).then(|| url.to_string())
}

#[derive(Serialize)]
struct ProjectEntry {
    name: String,
    repo_url: Option<String>,
    archived: bool,
    counted_s: f64,
    agent_s: f64,
}

async fn catalog(st: &St, session: Option<Session>) -> Res<Vec<ProjectEntry>> {
    let session = signed(session)?;
    let user = &session.user;
    let today = local_day(user.tz(), now());
    let first = today.checked_sub_days(Days::new(29)).unwrap_or(today);
    let c = st.pool.get().await?;
    let query = concat!(
        "SELECT p.id, p.repo_url, p.archived, COALESCE(t.counted, 0), COALESCE(t.agent, 0)
         FROM ", canon_projects!(), " p
         LEFT JOIN (
             SELECT project, sum(seconds) FILTER (WHERE class <> 'agent') AS counted,
                             sum(seconds) FILTER (WHERE class = 'agent') AS agent
             FROM user_days WHERE user_id = $1 AND day BETWEEN $2 AND $3 GROUP BY project
         ) t ON t.project = p.id
         ORDER BY p.last_seen DESC, p.id"
    );
    Ok(c.query(query, &[&user.id, &first, &today]).await?.iter().map(|r| ProjectEntry {
        name: r.get(0), repo_url: safe_repo_url(r.get(1)), archived: r.get(2),
        counted_s: r.get(3), agent_s: r.get(4),
    }).collect())
}

pub async fn list(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(catalog(&st, s).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchiveRequest {
    name: String,
    archived: bool,
    csrf: String,
}

#[derive(Serialize)]
struct ArchiveResult {
    name: String,
    archived: bool,
}

async fn set_archive(st: &St, session: Option<Session>, change: ArchiveRequest) -> Res<ArchiveResult> {
    let session = signed(session)?;
    session.check_csrf(&change.csrf)?;
    let missing = || err(StatusCode::NOT_FOUND, "no such project");
    if change.name.is_empty() || change.name.len() > 2048 { return Err(missing()); }

    let id = session.user.id;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Uploads and alias updates take this lock too. Old URLs must target the same
    // group as the catalog even when a rename arrives during this action.
    tx.query_one("SELECT id FROM users WHERE id = $1 FOR UPDATE", &[&id]).await?;
    let map = aliases::map(&tx, id).await?;
    let canonical = aliases::canonical(&map, &change.name);
    let affected = tx.execute(
        "UPDATE projects SET archived = $3 WHERE user_id = $1
         AND (id = $2 OR id IN (SELECT alias FROM project_aliases WHERE user_id = $1 AND canonical = $2))",
        &[&id, &canonical, &change.archived],
    ).await?;
    if affected == 0 { return Err(missing()); }
    tx.commit().await?;
    Ok(ArchiveResult { name: canonical.to_string(), archived: change.archived })
}

pub async fn archive(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(change): Json<ArchiveRequest>) -> Response {
    reply(set_archive(&st, s, change).await)
}

#[cfg(test)]
mod tests {
    use super::safe_repo_url;

    #[test]
    fn only_credential_free_https_repo_metadata_is_linked() {
        assert_eq!(safe_repo_url(Some("https://git.example.com/team/repo".into())).as_deref(), Some("https://git.example.com/team/repo"));
        for value in ["https://key@git.example.com/team/repo", "https://git.example.com/team/repo?key=secret",
            "https://git.example.com/team/repo#private", "http://git.example.com/team/repo", "javascript:alert(1)", "team/repo"] {
            assert_eq!(safe_repo_url(Some(value.into())), None);
        }
        assert_eq!(safe_repo_url(None), None);
    }
}

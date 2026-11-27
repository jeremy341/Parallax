//! Owner-entered labels/links for opaque projects. Never fetches a repository.
//! Editing these settings does not amend an immutable submitted packet.
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use deadpool_postgres::GenericClient;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

use crate::auth::MaybeSignedIn;
use crate::evidence::{response, signed};
use crate::util::{err, Res};
use crate::{aliases, audit, credit, live, St};

#[derive(Deserialize)]
pub struct ProjectQuery {
    project: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Update {
    csrf: String,
    project: String,
    display_name: Option<String>,
    repo_url: Option<String>,
    hidden: bool,
}

fn project_id(value: &str) -> Res<()> {
    if value.is_empty() || value.chars().count() > 200 || value.chars().any(char::is_control) {
        return Err(err(StatusCode::BAD_REQUEST, "invalid project"));
    }
    Ok(())
}

fn label(value: Option<&str>) -> Res<Option<String>> {
    let Some(value) = value else { return Ok(None) };
    if value.chars().any(char::is_control) || value.chars().count() > 80 {
        return Err(err(
            StatusCode::BAD_REQUEST,
            "display name must contain at most 80 characters and no control characters",
        ));
    }
    let value = value.trim();
    Ok((!value.is_empty()).then(|| value.to_string()))
}

fn repository(value: Option<&str>) -> Res<Option<String>> {
    let Some(value) = value else { return Ok(None) };
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    let invalid = || {
        err(StatusCode::BAD_REQUEST, "repository must be https://github.com/OWNER/REPOSITORY without credentials, query or fragment")
    };
    let tail = value
        .strip_prefix("https://github.com/")
        .ok_or_else(invalid)?;
    let parts: Vec<&str> = tail.strip_suffix('/').unwrap_or(tail).split('/').collect();
    let plain = |s: &&str| {
        !s.is_empty()
            && *s != "."
            && *s != ".."
            && s.len() <= 100
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
    };
    if parts.len() != 2 || !parts.iter().all(plain) || value.len() > 240 {
        return Err(invalid());
    }
    Ok(Some(format!(
        "https://github.com/{}/{}",
        parts[0], parts[1]
    )))
}

async fn read(c: &impl GenericClient, user_id: i64, project: &str) -> Res<Value> {
    let row = c
        .query_opt(
            "SELECT p.id,p.display_name,p.repo_url,
             (SELECT bool_or(m.hidden) FROM projects m WHERE m.user_id=p.user_id
              AND (m.id=p.id OR m.id IN (SELECT alias FROM project_aliases WHERE user_id=p.user_id AND canonical=p.id))) AS hidden
             FROM projects p WHERE p.user_id=$1 AND p.id=$2",
            &[&user_id, &project],
        )
        .await?
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "project not found"))?;
    Ok(json!({
        "project": row.get::<_, String>("id"),
        "display_name": row.get::<_, Option<String>>("display_name"),
        "repo_url": row.get::<_, Option<String>>("repo_url"),
        "hidden": row.get::<_, bool>("hidden")
    }))
}

/// Owner-entered labels only. Alias IDs stay out of the presentation map so
/// the API never changes a project's stable identity or duplicates its totals.
pub(crate) async fn labels(c: &impl GenericClient, user_id: i64) -> Res<BTreeMap<String, String>> {
    let rows = c.query(
        "SELECT p.id,p.display_name FROM projects p WHERE p.user_id=$1 AND p.display_name IS NOT NULL
         AND NOT EXISTS(SELECT 1 FROM project_aliases a WHERE a.user_id=p.user_id AND a.alias=p.id) ORDER BY p.id",
        &[&user_id],
    ).await?;
    Ok(rows.into_iter().map(|r| (r.get(0), r.get(1))).collect())
}

pub async fn get(
    State(st): State<St>,
    MaybeSignedIn(session): MaybeSignedIn,
    Query(query): Query<ProjectQuery>,
) -> Response {
    response(
        async {
            let session = signed(session)?;
            project_id(&query.project)?;
            let c = st.pool.get().await?;
            let map = aliases::map(&c, session.user.id).await?;
            read(
                &c,
                session.user.id,
                aliases::canonical(&map, &query.project),
            )
            .await
        }
        .await,
    )
}

pub async fn update(
    State(st): State<St>,
    MaybeSignedIn(session): MaybeSignedIn,
    Json(update): Json<Update>,
) -> Response {
    response(async {
        let session = signed(session)?;
        session.check_csrf(&update.csrf)?;
        project_id(&update.project)?;
        let name = label(update.display_name.as_deref())?;
        let url = repository(update.repo_url.as_deref())?;
        let mut c = st.pool.get().await?;
        let tx = c.transaction().await?;
        // Serializes with merge/unmerge and ingestion's alias refresh.
        credit::lock_user(&tx, session.user.id).await?;
        let map = aliases::map(&tx, session.user.id).await?;
        let project = aliases::canonical(&map, &update.project);
        let changed = tx.execute(
            "UPDATE projects SET display_name=$3,repo_url=$4,metadata_saved_at=now() WHERE user_id=$1 AND id=$2",
            &[&session.user.id, &project, &name, &url],
        ).await?;
        if changed != 1 {
            return Err(err(StatusCode::NOT_FOUND, "project not found"));
        }
        tx.execute(
            "UPDATE projects SET hidden=$3 WHERE user_id=$1 AND
             (id=$2 OR id IN (SELECT alias FROM project_aliases WHERE user_id=$1 AND canonical=$2))",
            &[&session.user.id, &project, &update.hidden],
        ).await?;
        audit::log(&tx, Some(session.user.id), "project.settings", Some(session.user.id), json!({
            "project": project, "hidden": update.hidden, "display_name_set": name.is_some(), "repo_url_set": url.is_some()
        })).await?;
        let body = read(&tx, session.user.id, project).await?;
        tx.commit().await?;
        st.boards.invalidate().await;
        live::publish(&st, session.user.id);
        Ok(body)
    }.await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_optional_bounded_and_control_free() {
        assert_eq!(
            label(Some("  My project  ")).unwrap(),
            Some("My project".into())
        );
        assert_eq!(label(Some("  ")).unwrap(), None);
        assert!(label(Some("secret\nname")).is_err());
        assert!(label(Some(&"界".repeat(81))).is_err());
        assert!(label(Some(&"界".repeat(80))).is_ok());
    }

    #[test]
    fn repository_is_only_a_github_project_link() {
        assert_eq!(
            repository(Some("https://github.com/user/repo/")).unwrap(),
            Some("https://github.com/user/repo".into())
        );
        for url in [
            "http://github.com/a/b",
            "https://github.com.evil/a/b",
            "https://u:p@github.com/a/b",
            "https://github.com/a/b?token=secret",
            "https://github.com/a/b#x",
            "https://github.com/a/b/tree/main",
            "https://github.com/a/b//",
            "https://github.com/a/%2e%2e",
            "https://github.com/a/..",
            "https://github.com:443/a/b",
            "file:///etc/passwd",
        ] {
            assert!(repository(Some(url)).is_err(), "{url}");
        }
    }
}

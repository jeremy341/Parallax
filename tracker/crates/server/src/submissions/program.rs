//! What a program reads about its submissions with its own key, and what an admin sets for a program.

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, Query, State};
use axum::http::{Extensions, HeaderMap, StatusCode};
use axum::response::Response;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use super::{body, ms, not_found, refuse, reply, select, Sub, Viewer, TEXT_MAX};
use crate::auth::{MaybeSignedIn, Session};
use crate::limits::{self, Bucket};
use crate::util::{bearer, err, Res};
use crate::{audit, programs, St};

const LISTED: i64 = 500;
const ABOUT_MAX: usize = TEXT_MAX / 4;

#[derive(Deserialize)]
pub struct ListQ {
    status: Option<String>,
    since_ms: Option<i64>,
    after_id: Option<i64>,
}

/// No notes, checks or pictures, and a held decision reads as waiting.
async fn list_body(st: &St, h: &HeaderMap, ext: &Extensions, q: ListQ) -> Res<Value> {
    let ip_key = limits::check_ip(st, Bucket::ApiLookup, ext, h)?;
    let key = match bearer(h) {
        Some(k) => programs::key_by_token(st, &k).await?,
        None => None,
    };
    let Some(key) = key else {
        limits::check(st, Bucket::FailedAuth, &ip_key)?;
        return Err(err(StatusCode::UNAUTHORIZED, "Send the program's key as a bearer token."));
    };
    limits::check(st, Bucket::Program, &key.id.to_string())?;
    if q.status.as_deref().is_some_and(|s| !["waiting", "approved", "rejected", "changes", "withdrawn"].contains(&s)) {
        return Err(refuse("There is no such status."));
    }
    let c = st.pool.get().await?;
    // The times compared and returned are those of events the participant reads too.
    let found: Vec<Sub> = c
        .query(
            &format!(
                "{} WHERE s.program_id = $1
                   AND ($2::text IS NULL OR CASE WHEN s.status = 'second_look' THEN 'waiting' ELSE s.status END = $2)
                   AND ($3::float8 IS NULL OR
                        (SELECT extract(epoch FROM max(e.at))::float8 FROM submission_events e WHERE e.submission_id = s.id AND e.mine IS NOT NULL) >= $3)
                   AND ($4::bigint IS NULL OR s.id > $4)
                 ORDER BY s.id LIMIT $5",
                select(false)
            ),
            &[&key.program_id, &q.status, &q.since_ms.map(|m| m as f64 / 1000.0), &q.after_id, &LISTED],
        )
        .await?
        .iter()
        .map(Sub::read)
        .collect();
    drop(c);
    let mut told = std::collections::HashSet::new();
    let mut out = Vec::new();
    for sub in &found {
        if told.insert(sub.user_id) {
            programs::audit_read(st, &key, sub.user_id, "submissions").await?;
        }
        let row = sub.row(false);
        out.push(json!({
            "id": sub.id, "username": sub.username, "title": sub.title, "repo_url": sub.repo_url, "demo_url": sub.demo_url,
            "status": row["status"], "claimed_secs": sub.claimed, "counted_secs": sub.counted, "approved_secs": sub.approved,
            "submitted_ms": ms(sub.submitted_at), "updated_ms": ms(sub.updated_mine),
        }));
    }
    Ok(json!({ "submissions": out }))
}

pub async fn list(State(st): State<St>, h: HeaderMap, ext: Extensions, Query(q): Query<ListQ>) -> Response {
    reply(list_body(&st, &h, &ext, q).await)
}

async fn admin(st: &St, session: Option<Session>) -> Res<Viewer> {
    let viewer = Viewer::of(st, session).await?;
    if !viewer.admin {
        return Err(not_found());
    }
    Ok(viewer)
}

async fn settings_body(st: &St, session: Option<Session>) -> Res<Value> {
    admin(st, session).await?;
    let c = st.pool.get().await?;
    let programs: Vec<Value> = c
        .query(
            "SELECT p.slug, p.name, p.about, p.open, p.second_look,
                    COALESCE((SELECT jsonb_agg(jsonb_build_object('username', u.username, 'name', u.display_name) ORDER BY u.username)
                              FROM program_reviewers r JOIN users u ON u.id = r.user_id WHERE r.program_id = p.id), '[]')
             FROM programs p ORDER BY p.name, p.slug",
            &[],
        )
        .await?
        .iter()
        .map(|r| {
            json!({ "slug": r.get::<_, &str>(0), "name": r.get::<_, &str>(1), "about": r.get::<_, &str>(2),
                    "open": r.get::<_, bool>(3), "second_look": r.get::<_, bool>(4), "reviewers": r.get::<_, Value>(5) })
        })
        .collect();
    Ok(json!({ "programs": programs }))
}

pub async fn settings(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(settings_body(&st, s).await)
}

#[derive(Deserialize)]
struct SaveForm {
    open: bool,
    second_look: bool,
    #[serde(default)]
    about: String,
}

async fn save_body(st: &St, session: Option<Session>, slug: &str, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let viewer = admin(st, session).await?;
    let f: SaveForm = body(&viewer.session, form)?;
    let about = super::text(&f.about, ABOUT_MAX, "description")?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let n = tx
        .execute("UPDATE programs SET open = $2, second_look = $3, about = $4 WHERE slug = $1", &[&slug, &f.open, &f.second_look, &about])
        .await?;
    if n == 0 {
        return Err(not_found());
    }
    audit::log(&tx, Some(viewer.id), "program.settings", None, json!({ "program": slug, "open": f.open, "second_look": f.second_look })).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

pub async fn save(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path(slug): Path<String>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(save_body(&st, s, &slug, form).await)
}

#[derive(Deserialize)]
struct ReviewerForm {
    username: String,
    add: bool,
}

async fn reviewers_body(st: &St, session: Option<Session>, slug: &str, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let viewer = admin(st, session).await?;
    let f: ReviewerForm = body(&viewer.session, form)?;
    let username = f.username.trim().trim_start_matches('@').to_lowercase();
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let program: i64 = tx.query_opt("SELECT id FROM programs WHERE slug = $1", &[&slug]).await?.ok_or_else(not_found)?.get(0);
    let user = tx
        .query_opt("SELECT id, trust FROM users WHERE username = $1", &[&username])
        .await?
        .ok_or_else(|| refuse("There is no account with that username."))?;
    let user_id: i64 = user.get(0);
    let changed = if f.add {
        if user.get::<_, &str>(1) == "banned" {
            return Err(refuse("A banned account cannot review."));
        }
        tx.execute(
            "INSERT INTO program_reviewers (program_id, user_id, added_by) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
            &[&program, &user_id, &viewer.id],
        )
        .await?
    } else {
        tx.execute("DELETE FROM program_reviewers WHERE program_id = $1 AND user_id = $2", &[&program, &user_id]).await?
    };
    if changed > 0 {
        let action = if f.add { "program.reviewer_add" } else { "program.reviewer_remove" };
        audit::log(&tx, Some(viewer.id), action, Some(user_id), json!({ "program": slug })).await?;
    }
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

pub async fn reviewers(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path(slug): Path<String>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(reviewers_body(&st, s, &slug, form).await)
}

//! Coding goals: a daily or weekly target, for everything or one project. Private: only the signed-in owner reads or
//! changes them, and no public page shows them. Weeks start on Monday, in the account's timezone.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::app::{reply, signed};
use crate::aliases::{self, canon_projects};
use crate::auth::{MaybeSignedIn, Session};
use crate::totals;
use crate::util::{err, now, Res};
use crate::St;

const MAX_GOALS: i64 = 10;

#[derive(Serialize)]
pub struct Goal {
    pub id: i64,
    pub period: String,
    pub project: Option<String>,
    pub target_s: i64,
    pub done_s: f64,
}

/// Each of the person's goals with the counted time of its period so far, daily ones first.
pub async fn progress(st: &St, user_id: i64, tz: Tz, at: f64) -> Res<(Vec<Goal>, totals::Counted)> {
    let counted = totals::counted(st, user_id, tz, at).await?;
    let goals = targets(st, user_id)
        .await?
        .into_iter()
        .map(|t| {
            let by = if t.period == "day" { &counted.day } else { &counted.week };
            Goal { id: t.id, done_s: totals::of(by, t.project.as_deref()), period: t.period, project: t.project, target_s: t.target_s }
        })
        .collect();
    Ok((goals, counted))
}

/// A goal as it is set now. An earlier target is not kept.
pub struct Target {
    pub id: i64,
    pub period: String,
    pub project: Option<String>,
    pub target_s: i64,
    /// When the goal was made, in Unix seconds. Changing the target leaves it.
    pub made: f64,
}

/// The person's goals, daily ones first.
pub async fn targets(st: &St, user_id: i64) -> Res<Vec<Target>> {
    let c = st.pool.get().await?;
    let map = aliases::map(&c, user_id).await?;
    let rows = c
        .query(
            "SELECT id, period, project, target_secs, extract(epoch FROM created_at)::float8 FROM goals
             WHERE user_id = $1 ORDER BY period, project NULLS FIRST, id",
            &[&user_id],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| Target {
            id: r.get(0),
            period: r.get(1),
            // A project merged since the goal was set is followed to where it went.
            project: r.get::<_, Option<String>>(2).map(|p| aliases::canonical(&map, &p).to_string()),
            target_s: r.get::<_, i32>(3).into(),
            made: r.get(4),
        })
        .collect())
}

async fn list_body(st: &St, s: Option<Session>) -> Res<Value> {
    let u = signed(s)?.user;
    let tz = u.tz();
    let (goals, counted) = progress(st, u.id, tz, now()).await?;
    let projects: Vec<String> = st
        .pool
        .get()
        .await?
        .query(&format!("SELECT p.id FROM {} p ORDER BY p.last_seen DESC, p.id", canon_projects!()), &[&u.id])
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    Ok(json!({
        "goals": goals, "projects": projects, "limit": MAX_GOALS, "timezone": tz.name(),
        "today": counted.today.to_string(), "week_from": counted.monday.to_string(),
    }))
}

pub async fn list(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(list_body(&st, s).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetRequest {
    period: String,
    #[serde(default)]
    project: Option<String>,
    target_minutes: i64,
    csrf: String,
}

/// Sets the target for one period and project, replacing the one there was.
async fn set_body(st: &St, s: Option<Session>, req: SetRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let user_id = s.user.id;
    let bad = |m: &str| err(StatusCode::BAD_REQUEST, m);
    let most = match req.period.as_str() {
        "day" => 24 * 60,
        "week" => 7 * 24 * 60,
        _ => return Err(bad("Choose day or week.")),
    };
    if !(1..=most).contains(&req.target_minutes) {
        return Err(bad("The target must be between a minute and the whole period."));
    }
    let secs = (req.target_minutes * 60) as i32;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Locked so two requests at once can't both fit under the limit.
    tx.query_one("SELECT id FROM users WHERE id = $1 FOR UPDATE", &[&user_id]).await?;
    let project = match req.project.filter(|p| !p.is_empty()) {
        None => None,
        Some(name) => {
            let map = aliases::map(&tx, user_id).await?;
            let name = aliases::canonical(&map, &name).to_string();
            tx.query_opt(&format!("SELECT 1 FROM {} p WHERE p.id = $2", canon_projects!()), &[&user_id, &name])
                .await?
                .ok_or_else(|| bad("No such project."))?;
            Some(name)
        }
    };
    let changed = tx
        .execute(
            "UPDATE goals SET target_secs = $4 WHERE user_id = $1 AND period = $2 AND project IS NOT DISTINCT FROM $3",
            &[&user_id, &req.period, &project, &secs],
        )
        .await?;
    if changed == 0 {
        let count: i64 = tx.query_one("SELECT count(*) FROM goals WHERE user_id = $1", &[&user_id]).await?.get(0);
        if count >= MAX_GOALS {
            return Err(err(StatusCode::CONFLICT, &format!("You can have up to {MAX_GOALS} goals. Remove one to add another.")));
        }
        tx.execute(
            "INSERT INTO goals (user_id, period, project, target_secs) VALUES ($1, $2, $3, $4)",
            &[&user_id, &req.period, &project, &secs],
        )
        .await?;
    }
    tx.commit().await?;
    Ok(json!({ "ok": true }))
}

pub async fn set(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<SetRequest>) -> Response {
    reply(set_body(&st, s, req).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteRequest {
    id: i64,
    csrf: String,
}

async fn delete_body(st: &St, s: Option<Session>, req: DeleteRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let gone = st.pool.get().await?.execute("DELETE FROM goals WHERE id = $1 AND user_id = $2", &[&req.id, &s.user.id]).await?;
    if gone == 0 {
        return Err(err(StatusCode::NOT_FOUND, "no such goal"));
    }
    Ok(json!({ "ok": true }))
}

pub async fn delete(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<DeleteRequest>) -> Response {
    reply(delete_body(&st, s, req).await)
}

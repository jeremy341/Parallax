//! One project by link: an address nobody can guess that shows the project's name, counted time by day, languages and
//! last active day, and nothing else. Off until the owner makes one, whether or not their profile is public. A hidden
//! project has none, and hiding it later stops the link.

use std::collections::BTreeMap;

use axum::extract::{Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use axum::Json;
use chrono::{Days, NaiveDate};
use parallax_core::union;
use serde::Deserialize;
use serde_json::{json, Value};

use super::app::{reply, signed};
use super::recap::language_runs;
use crate::aliases::{self, canon_projects};
use crate::api::stats::overlap;
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::{day_start, local_day, MAX_SPAN};
use crate::util::{err, now, random_token, Res};
use crate::St;

/// Days and languages cover this many days; the total covers everything.
const SPAN_DAYS: u64 = 365;
const LANGUAGES: usize = 12;

/// The static page reads the token from its query.
fn address(st: &St, token: &str) -> String {
    format!("{}/share/?p={token}", st.config.public_url)
}

async fn list_body(st: &St, s: Option<Session>) -> Res<Value> {
    let u = signed(s)?.user;
    let c = st.pool.get().await?;
    let map = aliases::map(&c, u.id).await?;
    let shares: Vec<Value> = c
        .query("SELECT project, token FROM project_shares WHERE user_id = $1 ORDER BY project", &[&u.id])
        .await?
        .iter()
        .map(|r| {
            let project: String = r.get(0);
            json!({ "project": aliases::canonical(&map, &project), "url": address(st, r.get(1)), "token": r.get::<_, String>(1) })
        })
        .collect();
    Ok(json!({ "shares": shares }))
}

pub async fn list(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(list_body(&st, s).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShareRequest {
    project: String,
    /// A new address; the old one stops working.
    #[serde(default)]
    renew: bool,
    csrf: String,
}

/// The ids a project has gone by, the current one first.
fn ids<'a>(map: &'a std::collections::HashMap<String, String>, current: &'a str) -> Vec<&'a str> {
    let mut ids = vec![current];
    ids.extend(map.iter().filter(|(_, to)| *to == current).map(|(from, _)| from.as_str()));
    ids
}

async fn make_body(st: &St, s: Option<Session>, req: ShareRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let user_id = s.user.id;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Two clicks at once must not leave two addresses.
    tx.query_one("SELECT id FROM users WHERE id = $1 FOR NO KEY UPDATE", &[&user_id]).await?;
    let map = aliases::map(&tx, user_id).await?;
    let project = aliases::canonical(&map, &req.project).to_string();
    let hidden: bool = tx
        .query_opt(&format!("SELECT hidden FROM {} p WHERE p.id = $2", canon_projects!()), &[&user_id, &project])
        .await?
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "no such project"))?
        .get(0);
    if hidden {
        return Err(err(StatusCode::CONFLICT, "This project is hidden. Show it before making a link for it."));
    }
    let ids = ids(&map, &project);
    let have = tx
        .query_opt("SELECT token FROM project_shares WHERE user_id = $1 AND project = ANY($2) ORDER BY created_at DESC LIMIT 1", &[&user_id, &ids])
        .await?
        .map(|r| r.get::<_, String>(0));
    let token = match have.filter(|_| !req.renew) {
        Some(token) => token,
        None => {
            let token = random_token("s")?;
            tx.execute("DELETE FROM project_shares WHERE user_id = $1 AND project = ANY($2)", &[&user_id, &ids]).await?;
            tx.execute("INSERT INTO project_shares (token, user_id, project) VALUES ($1, $2, $3)", &[&token, &user_id, &project]).await?;
            token
        }
    };
    tx.commit().await?;
    Ok(json!({ "project": project, "url": address(st, &token), "token": token }))
}

pub async fn make(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<ShareRequest>) -> Response {
    reply(make_body(&st, s, req).await)
}

async fn remove_body(st: &St, s: Option<Session>, req: ShareRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let c = st.pool.get().await?;
    let map = aliases::map(&c, s.user.id).await?;
    let project = aliases::canonical(&map, &req.project);
    let gone = c
        .execute("DELETE FROM project_shares WHERE user_id = $1 AND project = ANY($2)", &[&s.user.id, &ids(&map, project)])
        .await?;
    if gone == 0 {
        return Err(err(StatusCode::NOT_FOUND, "no such link"));
    }
    Ok(json!({ "ok": true }))
}

pub async fn remove(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<ShareRequest>) -> Response {
    reply(remove_body(&st, s, req).await)
}

#[derive(Deserialize)]
pub struct ShownQ {
    p: Option<String>,
}

/// Every reason there is nothing to show answers alike.
async fn shown_body(st: &St, q: ShownQ) -> Res<Value> {
    let gone = || err(StatusCode::NOT_FOUND, "This link doesn't work.");
    let token = q.p.filter(|t| !t.is_empty() && t.len() <= 80).ok_or_else(gone)?;
    let c = st.pool.get().await?;
    let row = c
        .query_opt(
            "SELECT s.user_id, s.project, u.timezone FROM project_shares s JOIN users u ON u.id = s.user_id
             WHERE s.token = $1 AND u.trust <> 'banned'",
            &[&token],
        )
        .await?
        .ok_or_else(gone)?;
    let (user_id, stored, tz): (i64, String, String) = (row.get(0), row.get(1), row.get(2));
    let tz: chrono_tz::Tz = tz.parse().unwrap_or(chrono_tz::UTC);
    let map = aliases::map(&c, user_id).await?;
    let project = aliases::canonical(&map, &stored).to_string();
    c.query_opt(&format!("SELECT 1 FROM {} p WHERE p.id = $2 AND NOT p.hidden", canon_projects!()), &[&user_id, &project])
        .await?
        .ok_or_else(gone)?;

    let t = now();
    let today = local_day(tz, t);
    let first = today.checked_sub_days(Days::new(SPAN_DAYS - 1)).unwrap_or(today);
    let totals = c
        .query_one(
            "SELECT COALESCE(sum(seconds), 0)::float8, max(day) FILTER (WHERE seconds > 0)
             FROM user_days WHERE user_id = $1 AND project = $2 AND class <> 'agent'",
            &[&user_id, &project],
        )
        .await?;
    let (total, last): (f64, Option<NaiveDate>) = (totals.get(0), totals.get(1));
    let days: Vec<Value> = c
        .query(
            "SELECT day, sum(seconds)::float8 FROM user_days
             WHERE user_id = $1 AND project = $2 AND class <> 'agent' AND day >= $3 AND day <= $4
             GROUP BY day HAVING sum(seconds) > 0 ORDER BY day",
            &[&user_id, &project, &first, &today],
        )
        .await?
        .iter()
        .map(|r| json!({ "date": r.get::<_, NaiveDate>(0).to_string(), "counted_s": r.get::<_, f64>(1).round() }))
        .collect();

    let (lo, hi) = (day_start(tz, first), t + 60.0);
    let stored_ids = ids(&map, &project);
    let spans = c
        .query(
            "SELECT start_ts, end_ts FROM spans
             WHERE user_id = $1 AND project = ANY($2) AND start_ts >= $5 AND start_ts < $4 AND end_ts > $3 AND class <> 'agent'",
            &[&user_id, &stored_ids, &lo, &hi, &(lo - MAX_SPAN)],
        )
        .await?;
    drop(c);
    let counted = union(spans.iter().map(|r| (r.get::<_, f64>(0).max(lo), r.get::<_, f64>(1).min(hi))).filter(|(a, b)| b > a).collect());
    let mut languages: BTreeMap<String, f64> = BTreeMap::new();
    for ((from, to), language) in language_runs(st, user_id, lo, hi).await? {
        let secs = overlap(&counted, from, to);
        if secs > 0.0 {
            *languages.entry(language).or_default() += secs;
        }
    }
    let mut languages: Vec<(String, f64)> = languages.into_iter().collect();
    languages.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    Ok(json!({
        "name": project,
        "counted_s": total.round(),
        "last_active": last.map(|d| d.to_string()),
        "from": first.to_string(),
        "to": today.to_string(),
        "days": days,
        "languages": languages.iter().take(LANGUAGES).map(|(name, s)| json!({ "name": name, "seconds": s.round() })).collect::<Vec<_>>(),
    }))
}

/// `GET /api/app/share?p=`: open to whoever has the address.
pub async fn shown(State(st): State<St>, Query(q): Query<ShownQ>) -> Response {
    let mut res = reply(shown_body(&st, q).await);
    res.headers_mut().insert(header::HeaderName::from_static("x-robots-tag"), HeaderValue::from_static("noindex"));
    res
}

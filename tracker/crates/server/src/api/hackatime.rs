//! The dashboard's side of a person's Hackatime account. Everything here is for its owner alone. The key goes in and
//! never comes back out.

use axum::extract::{DefaultBodyLimit, FromRequest, Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Days, NaiveDate, SecondsFormat, Utc};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{json, Value};

use super::app::{reply, signed};
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::local_day;
use crate::hackatime::{self, Failed};
use crate::limits::{self, Bucket};
use crate::util::{err, now, AppError, Res};
use crate::St;

/// Larger exports have to be made for a shorter range of dates.
const MAX_FILE: usize = 32 * 1024 * 1024;

pub fn routes() -> Router<St> {
    Router::new()
        .route("/api/app/hackatime", get(status))
        .route("/api/app/hackatime/key", post(save_key))
        .route("/api/app/hackatime/remove", post(remove))
        .route("/api/app/hackatime/import", post(import))
        .route("/api/app/hackatime/file", post(file).layer(DefaultBodyLimit::max(MAX_FILE)))
        .route("/api/app/hackatime/send", post(send))
}

fn failed(f: Failed) -> AppError {
    match f {
        Failed::Refused => err(StatusCode::BAD_REQUEST, "Hackatime didn't accept that key."),
        Failed::Later(_) => err(StatusCode::BAD_GATEWAY, "Couldn't get an answer from Hackatime. Try again later."),
    }
}

async fn status_body(st: &St, s: Option<Session>) -> Res<Value> {
    let u = signed(s)?.user;
    let c = st.pool.get().await?;
    let account = c
        .query_opt(
            "SELECT send, stopped_reason, last_sent_at, last_error, last_import_at FROM hackatime_accounts WHERE user_id = $1",
            &[&u.id],
        )
        .await?;
    let time = |t: Option<DateTime<Utc>>| t.map(|t| t.to_rfc3339_opts(SecondsFormat::Secs, true));
    // Hackatime's days beside what Parallax counted on those same days.
    let range = c.query_one("SELECT min(day), max(day) FROM hackatime_days WHERE user_id = $1", &[&u.id]).await?;
    let (from, to): (Option<NaiveDate>, Option<NaiveDate>) = (range.get(0), range.get(1));
    let mut imported = Value::Null;
    if let (Some(from), Some(to)) = (from, to) {
        let projects: Vec<Value> = c
            .query(
                "SELECT project, sum(seconds)::float8 FROM hackatime_days WHERE user_id = $1 GROUP BY project ORDER BY 2 DESC LIMIT 200",
                &[&u.id],
            )
            .await?
            .iter()
            .map(|r| json!({ "name": r.get::<_, String>(0), "seconds": r.get::<_, f64>(1) }))
            .collect();
        let total: f64 = c.query_one("SELECT COALESCE(sum(seconds), 0)::float8 FROM hackatime_days WHERE user_id = $1", &[&u.id]).await?.get(0);
        let parallax: f64 = c
            .query_one(
                "SELECT COALESCE(sum(seconds), 0)::float8 FROM user_days WHERE user_id = $1 AND day >= $2 AND day <= $3 AND class <> 'agent'",
                &[&u.id, &from, &to],
            )
            .await?
            .get(0);
        imported = json!({ "from": from.to_string(), "to": to.to_string(), "seconds": total, "parallax_seconds": parallax, "projects": projects });
    }
    Ok(match account {
        Some(r) => json!({
            "connected": true, "send": r.get::<_, bool>(0), "stopped_reason": r.get::<_, Option<String>>(1),
            "last_sent_at": time(r.get(2)), "last_error": r.get::<_, Option<String>>(3), "last_import_at": time(r.get(4)),
            "imported": imported,
        }),
        None => json!({ "connected": false, "send": false, "imported": imported }),
    })
}

async fn status(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(status_body(&st, s).await)
}

/// Who is asking, with the token checked and the calls to Hackatime limited.
fn asking(st: &St, s: Option<Session>, csrf: &str) -> Res<Session> {
    let s = signed(s)?;
    s.check_csrf(csrf)?;
    limits::check(st, Bucket::Hackatime, &s.user.id.to_string())?;
    Ok(s)
}

#[derive(Deserialize)]
struct KeyRequest {
    api_key: String,
    csrf: String,
}

async fn key_body(st: &St, s: Option<Session>, req: KeyRequest) -> Res<Value> {
    let s = asking(st, s, &req.csrf)?;
    let key = req.api_key.trim();
    if !(8..=200).contains(&key.len()) || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(err(StatusCode::BAD_REQUEST, "Paste the API key from Hackatime."));
    }
    hackatime::call(st, key, Method::GET, "/api/hackatime/v1/users/current", None).await.map_err(failed)?;
    // A new key may be another account: sending has to be turned on again.
    st.pool
        .get()
        .await?
        .execute(
            "INSERT INTO hackatime_accounts (user_id, api_key) VALUES ($1, $2)
             ON CONFLICT (user_id) DO UPDATE SET api_key = EXCLUDED.api_key, send = FALSE, stopped_reason = NULL,
                 attempts = 0, last_error = NULL",
            &[&s.user.id, &key],
        )
        .await?;
    Ok(json!({ "ok": true }))
}

async fn save_key(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<KeyRequest>) -> Response {
    reply(key_body(&st, s, req).await)
}

#[derive(Deserialize)]
struct Csrf {
    csrf: String,
}

/// Forgets the key and everything imported.
async fn remove_body(st: &St, s: Option<Session>, req: Csrf) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    tx.execute("DELETE FROM hackatime_accounts WHERE user_id = $1", &[&s.user.id]).await?;
    tx.execute("DELETE FROM hackatime_days WHERE user_id = $1", &[&s.user.id]).await?;
    tx.commit().await?;
    Ok(json!({ "ok": true }))
}

async fn remove(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<Csrf>) -> Response {
    reply(remove_body(&st, s, req).await)
}

type Totals = std::collections::BTreeMap<(NaiveDate, String), f64>;

/// Puts `totals` in place of what was imported for those days.
async fn store(st: &St, user_id: i64, from: NaiveDate, to: NaiveDate, totals: &Totals, source: &str) -> Res<()> {
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let tz = crate::credit::lock_user(&tx, user_id).await?;
    let erased = crate::history::load(&*tx, user_id).await?;
    tx.execute("DELETE FROM hackatime_days WHERE user_id = $1 AND day >= $2 AND day <= $3", &[&user_id, &from, &to]).await?;
    let (mut days, mut projects, mut secs) = (Vec::new(), Vec::new(), Vec::new());
    let kept = |day: &NaiveDate, project: &str| !erased.day_gone(*day, project, |t| local_day(tz, t));
    for ((day, project), s) in totals.iter().filter(|((day, project), _)| (from..=to).contains(day) && kept(day, project)) {
        days.push(*day);
        projects.push(project.clone());
        secs.push(*s);
    }
    tx.execute(
        "INSERT INTO hackatime_days (user_id, day, project, seconds, source)
         SELECT $1, d, p, s, $5 FROM unnest($2::date[], $3::text[], $4::float8[]) AS t(d, p, s)",
        &[&user_id, &days, &projects, &secs, &source],
    )
    .await?;
    tx.execute("UPDATE hackatime_accounts SET last_import_at = now() WHERE user_id = $1", &[&user_id]).await?;
    tx.commit().await?;
    Ok(())
}

async fn import_body(st: &St, s: Option<Session>, req: Csrf) -> Res<Value> {
    let u = asking(st, s, &req.csrf)?.user;
    let key: String = st
        .pool
        .get()
        .await?
        .query_opt("SELECT api_key FROM hackatime_accounts WHERE user_id = $1", &[&u.id])
        .await?
        .ok_or_else(|| err(StatusCode::CONFLICT, "Save your Hackatime key first."))?
        .get(0);
    let tz = u.tz();
    let to = local_day(tz, now());
    let from = to.checked_sub_days(Days::new(hackatime::IMPORT_DAYS - 1)).unwrap_or(to);
    let zone = crate::util::urlenc(tz.name());
    let path = format!("/api/hackatime/v1/users/current/summaries?start={from}&end={to}&timezone={zone}");
    let answer = hackatime::call(st, &key, Method::GET, &path, None).await.map_err(failed)?;
    let totals = hackatime::totals(&answer).ok_or_else(|| err(StatusCode::BAD_GATEWAY, "Hackatime's answer wasn't in the expected form."))?;
    store(st, u.id, from, to, &totals, "api").await?;
    Ok(json!({ "ok": true, "days": totals.keys().map(|k| k.0).collect::<std::collections::BTreeSet<_>>().len() }))
}

async fn import(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<Csrf>) -> Response {
    reply(import_body(&st, s, req).await)
}

#[derive(Deserialize)]
struct FileRequest {
    csrf: String,
    export: hackatime::Export,
}

async fn file_body(st: &St, s: Option<Session>, req: FileRequest) -> Res<Value> {
    let u = asking(st, s, &req.csrf)?.user;
    let tz = u.tz();
    let totals = tokio::task::spawn_blocking(move || hackatime::export_totals(req.export, tz))
        .await
        .map_err(anyhow::Error::from)?
        .ok_or_else(|| err(StatusCode::BAD_REQUEST, "That file has a time Parallax can't read."))?;
    let (Some(first), Some(last)) = (totals.keys().next(), totals.keys().next_back()) else {
        return Err(err(StatusCode::BAD_REQUEST, "That file has no time in it."));
    };
    store(st, u.id, first.0, last.0, &totals, "file").await?;
    Ok(json!({ "ok": true, "days": totals.keys().map(|k| k.0).collect::<std::collections::BTreeSet<_>>().len() }))
}

/// The file is read only for someone signed in.
async fn file(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, request: Request) -> Response {
    let s = match signed(s) {
        Ok(s) => s,
        Err(e) => return reply::<Value>(Err(e)),
    };
    match Json::<FileRequest>::from_request(request, &st).await {
        Ok(Json(req)) => reply(file_body(&st, Some(s), req).await),
        Err(e) => e.into_response(),
    }
}

#[derive(Deserialize)]
struct SendRequest {
    on: bool,
    csrf: String,
}

async fn send_body(st: &St, s: Option<Session>, req: SendRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    // Turning it on starts from now: nothing from before is sent.
    let changed = st
        .pool
        .get()
        .await?
        .execute(
            "UPDATE hackatime_accounts SET send = $2, send_since = CASE WHEN $2 AND NOT send THEN $3 ELSE send_since END,
                 stopped_reason = NULL, attempts = 0, last_error = NULL, next_attempt_at = now() WHERE user_id = $1",
            &[&s.user.id, &req.on, &now()],
        )
        .await?;
    if changed == 0 {
        return Err(err(StatusCode::CONFLICT, "Save your Hackatime key first."));
    }
    Ok(json!({ "ok": true }))
}

async fn send(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<SendRequest>) -> Response {
    reply(send_body(&st, s, req).await)
}

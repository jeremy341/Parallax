//! Webhook endpoints for the dashboard. Every route reads or changes only the signed-in person's own endpoints, and
//! every change checks the session's CSRF token. The signing secret is returned once, by create, and never again.

use axum::extract::State;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::app::{reply, signed};
use crate::audit;
use crate::auth::{MaybeSignedIn, Session};
use crate::outbound::{self, Refused};
use crate::util::{err, random_token, AppError, Res};
use crate::webhooks::{self, EVENTS, MAX_ENDPOINTS, TEST_EVENT};
use crate::St;

fn refusal(r: Refused) -> AppError {
    err(StatusCode::BAD_REQUEST, r.message())
}

fn rfc3339(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

#[derive(Serialize)]
struct EndpointView {
    id: i64,
    url: String,
    host: String,
    events: Vec<String>,
    created_at: String,
    disabled: bool,
    disabled_reason: Option<String>,
    failure_streak: i32,
    last_status: Option<i32>,
    last_attempt_at: Option<String>,
}

async fn list_for(st: &St, s: Option<Session>) -> Res<Value> {
    let s = signed(s)?;
    let c = st.pool.get().await?;
    let rows = c
        .query(
            "SELECT id, url, host, events, created_at, disabled_at IS NOT NULL, disabled_reason, failure_streak,
                    last_status, last_attempt_at
             FROM webhook_endpoints WHERE user_id = $1 ORDER BY id",
            &[&s.user.id],
        )
        .await?;
    let endpoints: Vec<EndpointView> = rows
        .iter()
        .map(|r| EndpointView {
            id: r.get(0),
            url: r.get(1),
            host: r.get(2),
            events: r.get(3),
            created_at: rfc3339(r.get(4)),
            disabled: r.get(5),
            disabled_reason: r.get(6),
            failure_streak: r.get(7),
            last_status: r.get(8),
            last_attempt_at: r.get::<_, Option<DateTime<Utc>>>(9).map(rfc3339),
        })
        .collect();
    Ok(json!({ "endpoints": endpoints, "limit": MAX_ENDPOINTS, "events": EVENTS }))
}

pub async fn list(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(list_for(&st, s).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateRequest {
    url: String,
    events: Vec<String>,
    csrf: String,
}

#[derive(Serialize)]
struct Created {
    id: i64,
    url: String,
    host: String,
    events: Vec<String>,
    created_at: String,
    /// Shown once. Store it on the receiving side; Parallax can't show it again.
    secret: String,
}

/// Each event once, from the three known names.
fn wanted_events(list: &[String]) -> Res<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for event in list {
        if !EVENTS.contains(&event.as_str()) {
            return Err(err(StatusCode::BAD_REQUEST, "Choose from device.connected, device.retired and day.summary."));
        }
        if !out.contains(event) {
            out.push(event.clone());
        }
    }
    if out.is_empty() {
        return Err(err(StatusCode::BAD_REQUEST, "Choose at least one event."));
    }
    Ok(out)
}

async fn count_endpoints(st: &St, user_id: i64) -> Res<i64> {
    let c = st.pool.get().await?;
    Ok(c.query_one("SELECT count(*) FROM webhook_endpoints WHERE user_id = $1", &[&user_id]).await?.get(0))
}

async fn create_for(st: &St, s: Option<Session>, req: CreateRequest) -> Res<Created> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let events = wanted_events(&req.events)?;
    let user_id = s.user.id;
    let full = || err(StatusCode::CONFLICT, &format!("You can have up to {MAX_ENDPOINTS} webhooks. Delete one to add another."));
    if count_endpoints(st, user_id).await? >= MAX_ENDPOINTS {
        return Err(full());
    }
    let url = outbound::parse_target(&req.url).map_err(refusal)?;
    let host = url.host_str().unwrap_or_default().to_string();
    // Checked now so a mistake shows up at once. Deliveries check it again, since DNS can change later.
    outbound::public_address(&host).await.map_err(refusal)?;
    let secret = random_token("whsec_")?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Locked so two creates at once can't both fit under the cap.
    tx.query_one("SELECT id FROM users WHERE id = $1 FOR UPDATE", &[&user_id]).await?;
    let count: i64 = tx.query_one("SELECT count(*) FROM webhook_endpoints WHERE user_id = $1", &[&user_id]).await?.get(0);
    if count >= MAX_ENDPOINTS {
        return Err(full());
    }
    let row = tx
        .query_one(
            "INSERT INTO webhook_endpoints (user_id, url, host, events, secret) VALUES ($1, $2, $3, $4, $5)
             RETURNING id, created_at",
            &[&user_id, &url.as_str(), &host, &events, &secret],
        )
        .await?;
    let id: i64 = row.get(0);
    let created_at: DateTime<Utc> = row.get(1);
    // The audit row names the host, never the URL or the secret.
    audit::log(&tx, Some(user_id), "webhook.create", Some(user_id), json!({ "id": id, "host": host, "events": events })).await?;
    tx.commit().await?;
    Ok(Created { id, url: url.to_string(), host, events, created_at: rfc3339(created_at), secret })
}

pub async fn create(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<CreateRequest>) -> Response {
    reply_with(StatusCode::CREATED, create_for(&st, s, req).await)
}

/// Like `reply`, with the status a success should have.
fn reply_with<T: Serialize>(status: StatusCode, r: Res<T>) -> Response {
    match r {
        Ok(body) => {
            let mut res = (status, Json(body)).into_response();
            res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            res
        }
        Err(e) => reply::<()>(Err(e)),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndpointRequest {
    id: i64,
    csrf: String,
}

async fn delete_for(st: &St, s: Option<Session>, req: EndpointRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let user_id = s.user.id;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let row = tx
        .query_opt("DELETE FROM webhook_endpoints WHERE id = $1 AND user_id = $2 RETURNING host", &[&req.id, &user_id])
        .await?;
    let Some(row) = row else {
        return Err(err(StatusCode::NOT_FOUND, "no such webhook"));
    };
    let host: String = row.get(0);
    audit::log(&tx, Some(user_id), "webhook.delete", Some(user_id), json!({ "id": req.id, "host": host })).await?;
    tx.commit().await?;
    Ok(json!({ "ok": true }))
}

pub async fn delete(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<EndpointRequest>) -> Response {
    reply(delete_for(&st, s, req).await)
}

async fn test_for(st: &St, s: Option<Session>, req: EndpointRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let user_id = s.user.id;
    let mut c = st.pool.get().await?;
    let row = c
        .query_opt("SELECT disabled_at IS NOT NULL FROM webhook_endpoints WHERE id = $1 AND user_id = $2", &[&req.id, &user_id])
        .await?;
    let Some(row) = row else {
        return Err(err(StatusCode::NOT_FOUND, "no such webhook"));
    };
    if row.get::<_, bool>(0) {
        return Err(err(StatusCode::CONFLICT, "This webhook was switched off after repeated failures. Delete it and add it again."));
    }
    let tx = c.transaction().await?;
    // One test at a time, so a slow receiver can't be loaded with tests that hold up everyone else's deliveries.
    // The row lock makes two requests at once take turns.
    tx.execute("SELECT 1 FROM webhook_endpoints WHERE id = $1 FOR NO KEY UPDATE", &[&req.id]).await?;
    let waiting = tx
        .query_opt(
            "SELECT 1 FROM webhook_deliveries WHERE endpoint_id = $1 AND event = $2 AND state = 'pending'",
            &[&req.id, &TEST_EVENT],
        )
        .await?;
    if waiting.is_some() {
        return Err(err(StatusCode::TOO_MANY_REQUESTS, "A test is already waiting for this webhook. Try again after it is sent."));
    }
    let queued = webhooks::queue_for_endpoint(
        &tx,
        user_id,
        req.id,
        TEST_EVENT,
        json!({ "message": "This is a test event from Parallax." }),
    )
    .await?;
    if !queued {
        return Err(err(StatusCode::TOO_MANY_REQUESTS, "Too many events are waiting for this webhook. Try again later."));
    }
    tx.commit().await?;
    Ok(json!({ "queued": true }))
}

pub async fn test(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<EndpointRequest>) -> Response {
    reply_with(StatusCode::ACCEPTED, test_for(&st, s, req).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_must_be_known_and_are_listed_once() {
        assert_eq!(
            wanted_events(&["day.summary".into(), "device.connected".into(), "day.summary".into()]).unwrap(),
            vec!["day.summary".to_string(), "device.connected".to_string()]
        );
        assert!(wanted_events(&[]).is_err());
        assert!(wanted_events(&["webhook.test".into()]).is_err(), "the test event is not a choice");
        assert!(wanted_events(&["session.created".into()]).is_err());
    }
}

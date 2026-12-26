//! What an upload passes before and after its body is read: who sent it, how often, how many at once, how big, and how
//! much one account may store in a day. A refusal never loses anything: devices and editors keep what was not accepted
//! and send it again.

use std::fmt;
use std::marker::PhantomData;
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use deadpool_postgres::GenericClient;
use futures_util::StreamExt;
use serde::de::{DeserializeOwned, Deserializer, IgnoredAny, SeqAccess, Visitor};
use serde::Deserialize;
use tokio::sync::SemaphorePermit;

use crate::api::device::{self, Device};
use crate::limits::{self, Bucket, Slot};
use crate::util::{err, AppError, Res};
use crate::St;

/// Bodies being received or stored at once, and how many of those may be one account's.
pub const RECEIVING: usize = 32;
pub const RECEIVING_PER_USER: usize = 2;
/// Uploads parsed and stored at once. A parsed batch takes many times its size in memory, and each holds a connection.
pub const STORING: usize = 4;
const BODY_WITHIN: Duration = Duration::from_secs(120);
const STORE_WAIT: Duration = Duration::from_secs(20);
const DISCARD_WITHIN: Duration = Duration::from_secs(10);
const BUSY_RETRY: u64 = 30;

/// A list of at most `MAX` items: the rest are read past without being kept, and `over` says there were more.
pub struct Capped<T, const MAX: usize> {
    pub items: Vec<T>,
    pub over: bool,
}

impl<'de, T: Deserialize<'de>, const MAX: usize> Deserialize<'de> for Capped<T, MAX> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Items<T, const MAX: usize>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>, const MAX: usize> Visitor<'de> for Items<T, MAX> {
            type Value = Capped<T, MAX>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a list")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut items = Vec::new();
                while items.len() < MAX {
                    match seq.next_element()? {
                        Some(item) => items.push(item),
                        None => return Ok(Capped { items, over: false }),
                    }
                }
                let mut over = false;
                while seq.next_element::<IgnoredAny>()?.is_some() {
                    over = true;
                }
                Ok(Capped { items, over })
            }
        }

        d.deserialize_seq(Items::<T, MAX>(PhantomData))
    }
}

/// Reads what the sender is still sending and throws it away, so a refusal reaches it: answering while a body is on its
/// way resets the connection, and a device would not learn that it has to sign in or update.
pub async fn discard(body: Body, max: usize) {
    let mut body = body.into_data_stream();
    let mut seen = 0;
    let _ = tokio::time::timeout(DISCARD_WITHIN, async {
        while let Some(Ok(chunk)) = body.next().await {
            seen += chunk.len();
            if seen > max {
                break;
            }
        }
    })
    .await;
}

fn busy() -> AppError {
    let mut e = err(StatusCode::SERVICE_UNAVAILABLE, "busy");
    e.retry_after = Some(BUSY_RETRY);
    e
}

/// The whole body, up to `max` bytes and within a deadline.
pub async fn read(headers: &HeaderMap, body: Body, max: usize) -> Res<Bytes> {
    let too_big = || err(StatusCode::PAYLOAD_TOO_LARGE, "body too large");
    let declared = headers.get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
    if declared.is_some_and(|n| n > max as u64) {
        discard(body, max).await;
        return Err(too_big());
    }
    match tokio::time::timeout(BODY_WITHIN, axum::body::to_bytes(body, max)).await {
        Ok(Ok(bytes)) => Ok(bytes),
        Ok(Err(_)) => Err(too_big()),
        Err(_) => Err(err(StatusCode::REQUEST_TIMEOUT, "the upload took too long")),
    }
}

/// An upload that may be stored. Its places are held until this is dropped.
pub struct Accepted<'a, T> {
    pub device: Device,
    pub data: T,
    pub bytes: usize,
    _receiving: Slot,
    _storing: SemaphorePermit<'a>,
}

/// Everything that can be decided from the headers, so nothing of a stranger's body is kept.
#[allow(clippy::result_large_err)] // The error is the response to send.
async fn admit(st: &St, headers: &HeaderMap, limit_key: &str, gate: impl Fn(&Device) -> Option<Response>) -> Result<(Device, Slot), Response> {
    let device = device::auth(st, headers).await.map_err(IntoResponse::into_response)?;
    limits::check(st, Bucket::Events, &format!("{limit_key}{}", device.user_id)).map_err(IntoResponse::into_response)?;
    if let Some(refusal) = gate(&device) {
        return Err(refusal);
    }
    let c = st.pool.get().await.map_err(|e| AppError::from(e).into_response())?;
    within_quota(&c, st, device.user_id).await.map_err(IntoResponse::into_response)?;
    let slot = st.receiving.try_enter(device.user_id).ok_or_else(|| busy().into_response())?;
    Ok((device, slot))
}

/// A device upload. `limit_key` keeps one kind of upload from using up another's rate, and `gate` may refuse the device
/// before its body is read.
#[allow(clippy::result_large_err)]
pub async fn receive<'a, T: DeserializeOwned>(
    st: &'a St,
    request: Request,
    max: usize,
    limit_key: &str,
    gate: impl Fn(&Device) -> Option<Response>,
) -> Result<Accepted<'a, T>, Response> {
    let (parts, body) = request.into_parts();
    let (device, slot) = match admit(st, &parts.headers, limit_key, gate).await {
        Ok(admitted) => admitted,
        Err(refusal) => {
            discard(body, max).await;
            return Err(refusal);
        }
    };
    let json = parts.headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).is_some_and(|v| v.starts_with("application/json"));
    if !json {
        discard(body, max).await;
        return Err(err(StatusCode::UNSUPPORTED_MEDIA_TYPE, "expected application/json").into_response());
    }
    let bytes = read(&parts.headers, body, max).await.map_err(IntoResponse::into_response)?;
    let storing = match tokio::time::timeout(STORE_WAIT, st.storing.acquire()).await {
        Ok(Ok(permit)) => permit,
        _ => return Err(busy().into_response()),
    };
    let len = bytes.len();
    let Json(data) = Json::<T>::from_bytes(&bytes).map_err(IntoResponse::into_response)?;
    Ok(Accepted { device, data, bytes: len, _receiving: slot, _storing: storing })
}

/// Seconds until the next UTC day, when the daily counts start again.
const UNTIL_TOMORROW: &str = "ceil(extract(epoch FROM ((now() AT TIME ZONE 'utc')::date + 1)::timestamp - (now() AT TIME ZONE 'utc')))::int8";

fn over_quota(secs: i64) -> AppError {
    let mut e = err(StatusCode::TOO_MANY_REQUESTS, "daily_quota");
    e.retry_after = Some(secs.max(1) as u64);
    e
}

/// Refuses early an account that has already used up today.
pub async fn within_quota(c: &impl GenericClient, st: &St, user_id: i64) -> Res<()> {
    let used = c
        .query_opt(
            &format!("SELECT {UNTIL_TOMORROW} FROM upload_usage WHERE user_id = $1 AND day = (now() AT TIME ZONE 'utc')::date AND (rows >= $2 OR bytes >= $3)"),
            &[&user_id, &st.config.daily_upload_rows, &st.config.daily_upload_bytes],
        )
        .await?;
    match used {
        Some(r) => Err(over_quota(r.get(0))),
        None => Ok(()),
    }
}

/// Counts what is being stored toward today's (UTC) limits and refuses what passes them. Call it last in the transaction
/// that stores the rows, so a refusal takes them back out, and every path locks the user row before this one.
pub async fn charge(tx: &impl GenericClient, st: &St, user_id: i64, rows: usize, bytes: usize) -> Res<()> {
    let r = tx
        .query_one(
            &format!(
                "INSERT INTO upload_usage (user_id, day, rows, bytes) VALUES ($1, (now() AT TIME ZONE 'utc')::date, $2, $3)
                 ON CONFLICT (user_id, day) DO UPDATE SET rows = upload_usage.rows + EXCLUDED.rows, bytes = upload_usage.bytes + EXCLUDED.bytes
                 RETURNING rows, bytes, {UNTIL_TOMORROW}"
            ),
            &[&user_id, &(rows as i64), &(bytes as i64)],
        )
        .await?;
    if r.get::<_, i64>(0) > st.config.daily_upload_rows || r.get::<_, i64>(1) > st.config.daily_upload_bytes {
        return Err(over_quota(r.get(2)));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_capped_list_stops_keeping_past_its_limit() {
        let fits: Capped<u32, 3> = serde_json::from_str("[1,2,3]").unwrap();
        assert_eq!((fits.items, fits.over), (vec![1, 2, 3], false));
        let over: Capped<u32, 3> = serde_json::from_str(r#"[1,2,3,"never parsed as a number"]"#).unwrap();
        assert_eq!((over.items, over.over), (vec![1, 2, 3], true));
        assert!(serde_json::from_str::<Capped<u32, 3>>("{}").is_err());
    }
}

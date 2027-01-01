//! The key and the answers of the routes under `/api/v1/program` that take one.

use axum::extract::rejection::JsonRejection;
use axum::http::{header, Extensions, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::{json, Value};

use super::coded;
use crate::limits::{self, Bucket};
use crate::programs::{self, Key};
use crate::util::{bearer, err, Res};
use crate::St;

pub(super) fn answer(r: Res<(StatusCode, Value)>) -> Response {
    let mut wait = None;
    let (status, body) = r.unwrap_or_else(|mut e| {
        wait = e.retry_after;
        if e.body.get("code").is_none() {
            let code = match e.status {
                StatusCode::UNAUTHORIZED => "unauthorized",
                StatusCode::NOT_FOUND => "not_found",
                StatusCode::TOO_MANY_REQUESTS => "rate_limited",
                s if s.is_server_error() => "internal",
                _ => "invalid",
            };
            e.body["code"] = json!(code);
        }
        (e.status, e.body)
    });
    let mut res = crate::api::app::reply(Ok(body));
    *res.status_mut() = status;
    if status == StatusCode::UNAUTHORIZED {
        res.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    }
    if let Some(secs) = wait {
        res.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(secs));
    }
    res.into_response()
}

/// The verified program of the key in the `Authorization` header. Asked on every request, so taking a program's
/// verification away ends its access to people's records at once.
pub(super) async fn program(st: &St, h: &HeaderMap, ext: &Extensions) -> Res<Key> {
    let key = any_program(st, h, ext).await?;
    if !key.verified {
        let message = "Only verified programs can read people's records and freeze claims. A Parallax admin verifies programs.";
        return Err(coded(StatusCode::FORBIDDEN, "not_verified", message));
    }
    Ok(key)
}

/// The program of the key in the `Authorization` header, verified or not.
pub(super) async fn any_program(st: &St, h: &HeaderMap, ext: &Extensions) -> Res<Key> {
    let ip_key = limits::check_ip(st, Bucket::ApiLookup, ext, h)?;
    let key = match bearer(h) {
        Some(k) => programs::key_by_token(st, &k).await?,
        None => None,
    };
    let Some(key) = key else {
        limits::check(st, Bucket::FailedAuth, &ip_key)?;
        return Err(err(StatusCode::UNAUTHORIZED, "Send your program key as a bearer token."));
    };
    limits::check(st, Bucket::Program, &key.id.to_string())?;
    Ok(key)
}

pub(super) fn parsed<T: serde::de::DeserializeOwned>(body: Result<Json<Value>, JsonRejection>) -> Res<T> {
    let Ok(Json(value)) = body else { return Err(coded(StatusCode::BAD_REQUEST, "invalid", "The request must be JSON of at most 64 KB.")) };
    serde_json::from_value(value).map_err(|e| coded(StatusCode::BAD_REQUEST, "invalid", &format!("Something is missing or has the wrong type: {e}.")))
}

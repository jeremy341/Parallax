//! What a program is given about a person who allowed it: the data API its server calls (`docs/program-api.md`), the
//! signed claims (`docs/claims.md`) and the submit link. Programs review in their own tools; nothing here decides
//! anything, and nothing here changes counted time or trust. One program never sees another's.

mod api;
pub(crate) mod checks;
mod claims;
mod data;
mod link;
mod run;
mod time;

use std::collections::HashMap;

use axum::extract::rejection::JsonRejection;
use axum::extract::DefaultBodyLimit;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub(crate) use link::set_form;

use crate::auth::Session;
use crate::util::{err, Res};
use crate::St;

/// A person's own claims and a program's submit link.
pub fn routes() -> Router<St> {
    Router::new()
        .route("/api/app/claims/{id}", get(claims::own))
        .route("/submit/{program}", get(link::page).post(link::send).layer(DefaultBodyLimit::max(128 * 1024)))
}

/// The endpoints a program's server calls with its key.
pub fn api_routes() -> Router<St> {
    let body = || DefaultBodyLimit::max(64 * 1024);
    Router::new()
        .route("/api/v1/program/key", get(data::key))
        .route("/api/v1/program/people/lookup", post(data::lookup).layer(body()))
        .route("/api/v1/program/people/{id}/time", get(data::time_of))
        .route("/api/v1/program/people/{id}/timeline", get(data::timeline))
        .route("/api/v1/program/people/{id}/checks", get(data::checks_of))
        .route("/api/v1/program/people/{id}/windows", get(data::windows_of))
        .route("/api/v1/program/people/{id}/pictures", get(data::pictures))
        .route("/api/v1/program/people/{id}/pictures/{request}/{at_ms}", get(data::picture))
        .route("/api/v1/program/claims", post(data::claim_new).layer(body()))
        .route("/api/v1/program/claims/{id}", get(data::claim_get))
}

pub(crate) fn not_found() -> crate::util::AppError {
    err(StatusCode::NOT_FOUND, "Not found.")
}

pub(crate) fn refuse(message: &str) -> crate::util::AppError {
    err(StatusCode::BAD_REQUEST, message)
}

/// An error with the word the caller can act on.
fn coded(status: StatusCode, code: &str, message: &str) -> crate::util::AppError {
    let mut e = err(status, message);
    e.body["code"] = json!(code);
    e
}

/// The body of a write, after its session token has been checked.
pub(crate) fn body<T: serde::de::DeserializeOwned>(session: &Session, body: Result<Json<Value>, JsonRejection>) -> Res<T> {
    let Ok(Json(value)) = body else { return Err(refuse("The request must be JSON.")) };
    session.check_csrf(value.get("csrf").and_then(Value::as_str).unwrap_or(""))?;
    serde_json::from_value(value).map_err(|_| refuse("Something in the form is missing or has the wrong type."))
}

/// How the chosen projects are read after merges made since sending. A hidden project's name is never given, and nor
/// are its commits.
struct Names {
    /// The ids the chosen projects are stored under now, to ask the record with.
    canonical: Vec<String>,
    /// The recorded ids whose commits may be read.
    recorded: Vec<String>,
    /// From a stored id to the name it is shown under.
    shown: HashMap<String, String>,
}

impl Names {
    fn show(&self, id: &str) -> String {
        self.shown.get(id).map_or(id, String::as_str).to_string()
    }
}


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Stretch {
    pub start: f64,
    pub end: f64,
    pub kind: String,
    pub project: String,
}

fn ms(secs: f64) -> i64 {
    (secs * 1000.0).round() as i64
}

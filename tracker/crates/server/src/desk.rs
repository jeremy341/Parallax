//! `/review` and everything below it is the review desk, a Node app of its own (`review/`). The server passes these
//! requests on to the one address in `PARALLAX_REVIEW_APP` and hands the answer back as it arrives.

use std::time::Duration;

use axum::body::{to_bytes, Body};
use axum::extract::{Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::any;
use axum::Router;

use crate::security::DeskPage;
use crate::{limits, St};

/// What one request to the desk may carry. Its forms are far smaller.
const BODY: usize = 1024 * 1024;

/// The cookies the desk may set. It answers on the server's own origin, so no other is passed on.
const COOKIES: [&str; 1] = ["theme"];

const HOP_BY_HOP: [&str; 9] = ["connection", "keep-alive", "proxy-authenticate", "proxy-authorization",
    "proxy-connection", "te", "trailer", "transfer-encoding", "upgrade"];

pub fn client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(60))
        .build()
}

pub fn routes() -> Router<St> {
    Router::new()
        .route("/review", any(pass))
        .route("/review/", any(pass))
        .route("/review/{*rest}", any(pass))
}

fn strip(headers: &mut HeaderMap) {
    let named: Vec<String> = headers.get_all(header::CONNECTION).iter().filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(',')).map(|n| n.trim().to_ascii_lowercase()).collect();
    for name in HOP_BY_HOP.into_iter().chain(named.iter().map(String::as_str)) {
        headers.remove(name);
    }
}

fn keep_own_cookies(headers: &mut HeaderMap) {
    let ours = |v: &&HeaderValue| v.to_str().is_ok_and(|v| v.split_once('=').is_some_and(|c| COOKIES.contains(&c.0.trim())));
    let kept: Vec<HeaderValue> = headers.get_all(header::SET_COOKIE).iter().filter(ours).cloned().collect();
    headers.remove(header::SET_COOKIE);
    for cookie in kept {
        headers.append(header::SET_COOKIE, cookie);
    }
}

fn page(status: StatusCode, text: &'static str) -> Response {
    (status, Html(format!("<!doctype html><meta charset=\"utf-8\"><title>Review desk</title><p>{text}</p>"))).into_response()
}

async fn pass(State(st): State<St>, req: Request) -> Response {
    let Some(base) = &st.config.review_app else {
        return page(StatusCode::NOT_FOUND, "The review desk is not installed on this server.");
    };
    let (parts, body) = req.into_parts();
    let Ok(body) = to_bytes(body, BODY).await else {
        return page(StatusCode::PAYLOAD_TOO_LARGE, "That is too much to send at once.");
    };

    // What the desk is told about the visitor is the server's own, never what the visitor sent.
    let mut headers = parts.headers.clone();
    strip(&mut headers);
    let theirs: Vec<_> = headers.keys()
        .filter(|k| {
            let k = k.as_str();
            k.starts_with("x-forwarded-") || k.starts_with("x-middleware-")
                || ["host", "content-length", "expect", "forwarded", "x-real-ip"].contains(&k)
        })
        .cloned()
        .collect();
    for name in theirs {
        headers.remove(name);
    }
    let ip = limits::client_ip(&parts.extensions, &parts.headers, &st.config.trusted_proxies).to_string();
    let proto = if st.config.https() { "https" } else { "http" };
    for (name, value) in [("x-forwarded-host", st.config.host()), ("x-forwarded-proto", proto), ("x-forwarded-for", &ip)] {
        if let Ok(value) = HeaderValue::from_str(value) {
            headers.insert(name, value);
        }
    }

    // `base` is an origin and the path starts with `/`, so no path can name another host.
    let path = parts.uri.path_and_query().map_or("/review", |p| p.as_str());
    let mut out = st.desk.request(parts.method, format!("{base}{path}")).headers(headers);
    if !body.is_empty() {
        out = out.body(body);
    }
    match out.send().await {
        Ok(answer) => {
            let (mut head, body) = axum::http::Response::from(answer).into_parts();
            strip(&mut head.headers);
            keep_own_cookies(&mut head.headers);
            head.extensions.insert(DeskPage);
            Response::from_parts(head, Body::new(body))
        }
        Err(error) => {
            tracing::warn!(error = %error.without_url(), "the review desk did not answer");
            page(StatusCode::BAD_GATEWAY, "The review desk is not answering. Try again in a moment.")
        }
    }
}

use std::time::Instant;

use axum::body::to_bytes;
use axum::extract::{MatchedPath, Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::util::{b64url, err, random_bytes};
use crate::St;

#[derive(Clone)]
pub struct Nonce(pub String);

const PERMISSIONS: &str = "accelerometer=(), camera=(), geolocation=(), gyroscope=(), magnetometer=(), microphone=(), payment=(), usb=(), interest-cohort=()";

// Inline styles stay allowed (the landing page and the bars use them): they can't run script and askama escapes every value.
fn csp(nonce: &str, workspace_frame: bool) -> String {
    let ancestors = if workspace_frame { "'self'" } else { "'none'" };
    format!(
        "default-src 'self'; script-src 'self' 'nonce-{nonce}'; style-src 'self'; style-src-attr 'unsafe-inline'; \
         img-src 'self' data:; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; \
         form-action 'self'; frame-ancestors {ancestors}"
    )
}

#[derive(Clone)]
struct AstroPage;

/// An answer from the review desk's server, whose own security headers stand.
#[derive(Clone)]
pub(crate) struct DeskPage;

/// Only authorized handlers mark dashboard workspace HTML.
#[derive(Clone)]
pub(crate) struct WorkspaceDocument;

/// Fetch metadata is a layout hint, not authorization. Requiring the browser's
/// same-origin frame hint limits the exception to the dashboard.
pub(crate) fn is_workspace_frame(headers: &axum::http::HeaderMap) -> bool {
    headers
        .get("sec-fetch-dest")
        .is_some_and(|value| value == "iframe")
        && headers
            .get("sec-fetch-site")
            .is_some_and(|value| value == "same-origin")
}

const HTML_SNIFF_LIMIT: usize = 64 * 1024;
const HTML_READ_LIMIT: usize = 2 * 1024 * 1024;

fn proven_astro_generated(html: &[u8]) -> bool {
    // Astro emits a per-page hash CSP meta tag; nest-build verifies it for built pages.
    html.windows(b"content-security-policy".len())
        .any(|w| w.eq_ignore_ascii_case(b"content-security-policy"))
}

/// Astro emits a per-page hash CSP in its document, including its
/// generated hydration scripts. The backend nonce does not apply to those proven pages.
pub async fn astro_page(req: Request, next: Next) -> Response {
    let path = req.uri().path().to_owned();
    let app_document = ["/app", "/programs"].iter().any(|page| path.strip_prefix(page).is_some_and(|rest| rest.is_empty() || rest.starts_with('/')));
    let built_asset = path.starts_with("/_astro/");
    let res = next.run(req).await;
    let (mut parts, body) = res.into_parts();
    let is_html = parts
        .headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("text/html"));
    let mut res = if is_html {
        match to_bytes(body, HTML_READ_LIMIT).await {
            Ok(bytes) => {
                let sniff = &bytes[..bytes.len().min(HTML_SNIFF_LIMIT)];
                if proven_astro_generated(sniff) {
                    parts.extensions.insert(AstroPage);
                }
                Response::from_parts(parts, axum::body::Body::from(bytes))
            }
            Err(_) => {
                // A page too large to inspect is a server fault: fail loudly instead of serving a blank page.
                tracing::error!(%path, "html response is larger than the inspection limit");
                return err(StatusCode::INTERNAL_SERVER_ERROR, "page too large").into_response();
            }
        }
    } else {
        Response::from_parts(parts, body)
    };
    if app_document {
        // Read the current HTML on each open so it never points at bundles from a previous deploy.
        res.headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    } else if built_asset && (res.status().is_success() || res.status() == StatusCode::NOT_MODIFIED)
    {
        // Astro's generated filenames include a content hash.
        res.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        );
    }
    res
}

#[cfg(test)]
thread_local! {
    static FAIL_NONCE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A fresh CSP nonce, or `None` when the system random source fails. A predictable nonce would defeat the policy.
fn make_nonce() -> Option<String> {
    #[cfg(test)]
    if FAIL_NONCE.with(|f| f.get()) {
        return None;
    }
    random_bytes::<16>().ok().map(|b| b64url(&b))
}

pub async fn headers(State(st): State<St>, mut req: Request, next: Next) -> Response {
    let Some(nonce) = make_nonce() else {
        tracing::error!("no secure random bytes for the CSP nonce");
        return err(StatusCode::INTERNAL_SERVER_ERROR, "server error").into_response();
    };
    req.extensions_mut().insert(Nonce(nonce.clone()));
    let frame_request = is_workspace_frame(req.headers());
    let mut res = next.run(req).await;
    let workspace_frame = frame_request && res.extensions().get::<WorkspaceDocument>().is_some();
    // A 304 keeps the cached page, whose own policy a new one would replace and so block its scripts.
    let own_policy = res.extensions().get::<AstroPage>().is_some() || res.status() == StatusCode::NOT_MODIFIED;
    let desk = res.extensions().get::<DeskPage>().is_some();
    let h = res.headers_mut();
    if desk {
        // The server only adds what the desk left out.
        h.entry(header::X_CONTENT_TYPE_OPTIONS).or_insert(HeaderValue::from_static("nosniff"));
        h.entry(header::X_FRAME_OPTIONS).or_insert(HeaderValue::from_static("DENY"));
        h.entry(header::REFERRER_POLICY).or_insert(HeaderValue::from_static("same-origin"));
        if st.config.https() {
            h.insert("strict-transport-security", HeaderValue::from_static("max-age=31536000"));
        }
        return res;
    }
    if !own_policy {
        if let Ok(v) = HeaderValue::from_str(&csp(&nonce, workspace_frame)) {
            h.insert(header::CONTENT_SECURITY_POLICY, v);
        }
    }
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("same-origin"),
    );
    h.insert(
        header::X_FRAME_OPTIONS,
        HeaderValue::from_static(if workspace_frame {
            "SAMEORIGIN"
        } else {
            "DENY"
        }),
    );
    h.insert("permissions-policy", HeaderValue::from_static(PERMISSIONS));
    h.insert(
        "cross-origin-opener-policy",
        HeaderValue::from_static("same-origin"),
    );
    if st.config.https() {
        h.insert(
            "strict-transport-security",
            HeaderValue::from_static("max-age=31536000"),
        );
    }
    // Workspace framing checks both fetch-metadata headers. Vary so caches key on them.
    h.append(header::VARY, HeaderValue::from_static("Sec-Fetch-Dest"));
    h.append(header::VARY, HeaderValue::from_static("Sec-Fetch-Site"));
    res
}

/// API responses can contain per-user data or one-time credentials. Never let a cache retain them.
pub async fn no_store(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

/// Only the route pattern is logged: paths and queries can carry codes or api keys.
pub async fn log(req: Request, next: Next) -> Response {
    let start = Instant::now();
    let method = req.method().clone();
    let route = req
        .extensions()
        .get::<MatchedPath>()
        .map_or("-", |p| p.as_str())
        .to_string();
    let res = next.run(req).await;
    let status = res.status().as_u16();
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    if status >= 500 {
        tracing::warn!(method = %method, route = %route, status, ms = %format!("{ms:.1}"), "request");
    } else {
        tracing::info!(method = %method, route = %route, status, ms = %format!("{ms:.1}"), "request");
    }
    res
}

pub async fn same_origin(State(st): State<St>, req: Request, next: Next) -> Response {
    if !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        let origin = req
            .headers()
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok());
        if origin != Some(st.config.public_url.as_str()) {
            return err(StatusCode::FORBIDDEN, "cross-origin form").into_response();
        }
    }
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::middleware::from_fn;
    use axum::response::Html;
    use axum::routing::get;
    use axum::Router;
    use tower::ServiceExt;

    use super::*;

    #[tokio::test]
    async fn app_documents_stay_fresh_and_versioned_assets_can_stay_cached() {
        let routes = Router::new()
            .route(
                "/app/",
                get(|| async {
                    Html(r#"<meta http-equiv="content-security-policy" content="default-src 'self'"><title>Dashboard</title>"#)
                }),
            )
            .route("/_astro/app.ABCD.js", get(|| async { StatusCode::NOT_MODIFIED }))
            .layer(from_fn(astro_page));
        let doc = routes
            .clone()
            .oneshot(
                Request::get("/app/?view=trends")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(doc.headers()[header::CACHE_CONTROL], "no-store");
        assert!(doc.extensions().get::<AstroPage>().is_some());

        let asset = routes
            .oneshot(
                Request::get("/_astro/app.ABCD.js")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            asset.headers()[header::CACHE_CONTROL],
            "public, max-age=31536000, immutable"
        );
    }

    #[tokio::test]
    async fn static_html_without_astro_csp_is_not_treated_as_astro_page() {
        let routes = Router::new()
            .route("/static.html", get(|| async { Html("<h1>plain</h1>") }))
            .layer(from_fn(astro_page));
        let res = routes
            .oneshot(Request::get("/static.html").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert!(res.extensions().get::<AstroPage>().is_none());
    }

    #[tokio::test]
    async fn program_pages_are_not_kept_and_a_not_modified_answer_brings_no_policy() {
        let config = crate::config::Config::from_vars(|k| {
            let value = match k {
                "DATABASE_URL" => "postgres://nobody@127.0.0.1:1/none",
                "PUBLIC_URL" => "http://127.0.0.1",
                "PARALLAX_AUTH" => "mock",
                "HCA_CLIENT_SECRET" => "test-secret",
                _ => return None,
            };
            Some(value.to_string())
        })
        .unwrap();
        let pool = crate::db::pool("postgres://nobody@127.0.0.1:1/none").unwrap();
        let st = crate::App::new(config, pool).unwrap();
        let routes = Router::new()
            .route("/programs/", get(|| async { StatusCode::OK }))
            .route("/programs/x", get(|| async { StatusCode::OK }))
            .route("/docs/", get(|| async { StatusCode::NOT_MODIFIED }))
            .layer(from_fn(astro_page))
            .layer(axum::middleware::from_fn_with_state(st, headers));
        let ask = |path: &str| routes.clone().oneshot(Request::get(path).body(Body::empty()).unwrap());
        for path in ["/programs/", "/programs/x"] {
            assert_eq!(ask(path).await.unwrap().headers()[header::CACHE_CONTROL], "no-store", "{path}");
        }
        let res = ask("/docs/").await.unwrap();
        assert!(res.headers().get(header::CONTENT_SECURITY_POLICY).is_none(), "{:?}", res.headers());
    }

    #[test]
    fn a_failed_random_source_gives_no_nonce_instead_of_a_predictable_one() {
        FAIL_NONCE.with(|f| f.set(true));
        let failed = make_nonce();
        FAIL_NONCE.with(|f| f.set(false));
        assert!(failed.is_none());
        let first = make_nonce().unwrap();
        assert_ne!(first, b64url(&[0u8; 16]));
        assert_ne!(first, make_nonce().unwrap());
    }

    #[tokio::test]
    async fn html_too_large_to_inspect_is_an_error_not_a_blank_page() {
        let routes = Router::new()
            .route("/big.html", get(|| async { Html("a".repeat(HTML_READ_LIMIT + 1)) }))
            .layer(from_fn(astro_page));
        let res = routes
            .oneshot(Request::get("/big.html").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }
}

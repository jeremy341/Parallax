use std::time::Instant;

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

/// Only authorized handlers mark dashboard workspace HTML.
#[derive(Clone)]
pub(crate) struct WorkspaceDocument;

/// Fetch metadata is a layout hint, not authorization. Requiring the browser's
/// same-origin frame hint limits the exception to the dashboard.
pub(crate) fn is_workspace_frame(headers: &axum::http::HeaderMap) -> bool {
    headers.get("sec-fetch-dest").is_some_and(|value| value == "iframe")
        && headers.get("sec-fetch-site").is_some_and(|value| value == "same-origin")
}

/// Astro emits a per-page hash CSP in its document, including its
/// generated hydration scripts. The backend nonce does not apply.
pub async fn astro_page(req: Request, next: Next) -> Response {
    let path = req.uri().path();
    let app_document = path == "/app" || path.starts_with("/app/");
    let built_asset = path.starts_with("/_astro/");
    let mut res = next.run(req).await;
    if res.headers().get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("text/html"))
    {
        res.extensions_mut().insert(AstroPage);
    }
    if app_document {
        // Read the current HTML on each open so it never points at bundles from a previous deploy.
        res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    } else if built_asset && (res.status().is_success() || res.status() == StatusCode::NOT_MODIFIED) {
        // Astro's generated filenames include a content hash.
        res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=31536000, immutable"));
    }
    res
}

pub async fn headers(State(st): State<St>, mut req: Request, next: Next) -> Response {
    let nonce = match random_bytes::<16>() {
        Ok(b) => b64url(&b),
        Err(e) => return crate::util::AppError::from(e).into_response(),
    };
    req.extensions_mut().insert(Nonce(nonce.clone()));
    let frame_request = is_workspace_frame(req.headers());
    let mut res = next.run(req).await;
    let workspace_frame = frame_request && res.extensions().get::<WorkspaceDocument>().is_some();
    let astro = res.extensions().get::<AstroPage>().is_some();
    let h = res.headers_mut();
    if !astro {
        if let Ok(v) = HeaderValue::from_str(&csp(&nonce, workspace_frame)) {
            h.insert(header::CONTENT_SECURITY_POLICY, v);
        }
    }
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("same-origin"));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static(if workspace_frame { "SAMEORIGIN" } else { "DENY" }));
    h.insert("permissions-policy", HeaderValue::from_static(PERMISSIONS));
    h.insert("cross-origin-opener-policy", HeaderValue::from_static("same-origin"));
    if st.config.https() {
        h.insert("strict-transport-security", HeaderValue::from_static("max-age=31536000"));
    }
    res
}

/// API responses can contain per-user data or one-time credentials. Never let a cache retain them.
pub async fn no_store(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

/// Only the route pattern is logged: paths and queries can carry codes or api keys.
pub async fn log(req: Request, next: Next) -> Response {
    let start = Instant::now();
    let method = req.method().clone();
    let route = req.extensions().get::<MatchedPath>().map_or("-", |p| p.as_str()).to_string();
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
        let origin = req.headers().get(header::ORIGIN).and_then(|v| v.to_str().ok());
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
            .route("/app/", get(|| async { Html("<title>Dashboard</title>") }))
            .route("/_astro/app.ABCD.js", get(|| async { StatusCode::NOT_MODIFIED }))
            .layer(from_fn(astro_page));
        let doc = routes.clone().oneshot(Request::get("/app/?view=trends").body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(doc.headers()[header::CACHE_CONTROL], "no-store");
        assert!(doc.extensions().get::<AstroPage>().is_some());

        let asset = routes.oneshot(Request::get("/_astro/app.ABCD.js").body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(asset.headers()[header::CACHE_CONTROL], "public, max-age=31536000, immutable");
    }
}

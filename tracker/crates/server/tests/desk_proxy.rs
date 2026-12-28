//! `/review` is passed on to the review desk's own server, and the desk's calls back are counted by session.

mod common;

use axum::body::Body;
use axum::extract::Request;
use axum::http::{header, Method, StatusCode};
use axum::response::IntoResponse;
use common::TestApp;
use parallax_server::limits::Bucket;
use serde_json::{json, Value};

/// A stand-in for the desk that says what it was sent.
async fn desk() -> (String, tokio::task::AbortHandle) {
    async fn say(req: Request) -> axum::response::Response {
        let (parts, body) = req.into_parts();
        if parts.uri.path() == "/review/away" {
            return (StatusCode::TEMPORARY_REDIRECT, [(header::LOCATION, "http://elsewhere.invalid/")]).into_response();
        }
        let body = axum::body::to_bytes(body, 4 << 20).await.unwrap();
        let headers: serde_json::Map<String, Value> = parts.headers.iter()
            .map(|(k, v)| (k.to_string(), json!(v.to_str().unwrap_or("")))).collect();
        let said = json!({ "method": parts.method.as_str(), "path": parts.uri.to_string(), "headers": headers, "bytes": body.len() });
        let cookies = axum::response::AppendHeaders([(header::SET_COOKIE, "theme=dark; Path=/review"),
            (header::SET_COOKIE, "parallax_session=theirs; Path=/"), (header::SET_COOKIE, "themes=x")]);
        (cookies, [(header::CONTENT_SECURITY_POLICY.as_str(), "desk policy"), ("keep-alive", "timeout=5")], said.to_string()).into_response()
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let router = axum::Router::new().fallback(say);
    (url, tokio::spawn(async move { axum::serve(listener, router).await.unwrap() }).abort_handle())
}

#[tokio::test]
async fn review_is_passed_on_and_nothing_the_visitor_claims_goes_with_it() {
    let (url, served) = desk().await;
    let app = TestApp::with(&[("PARALLAX_REVIEW_APP", &url)]).await;
    let origin = app.st.config.public_url.clone();
    let req = |method: Method, path: &str, body: Vec<u8>| {
        Request::builder().method(method).uri(path).header(header::ORIGIN, &origin).body(Body::from(body)).unwrap()
    };
    let mut sent = req(Method::POST, "/review/games/s/1?show=done", b"abc".to_vec());
    for (name, value) in [("cookie", "parallax_session=x"), ("x-forwarded-for", "6.6.6.6"), ("x-forwarded-host", "evil.invalid"),
                          ("x-forwarded-port", "1"), ("forwarded", "for=6.6.6.6"), ("x-middleware-subrequest", "1"),
                          ("connection", "x-secret"), ("x-secret", "1"), ("proxy-authorization", "x"), ("next-action", "abc")] {
        sent.headers_mut().insert(header::HeaderName::from_static(name), value.parse().unwrap());
    }
    let res = app.send(sent).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.headers[header::CONTENT_SECURITY_POLICY], "desk policy");
    assert_eq!(res.headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert!(!res.headers.contains_key("keep-alive"));
    // The desk shares the server's origin, so it may set only the cookie it uses.
    let cookies: Vec<_> = res.headers.get_all(header::SET_COOKIE).iter().filter_map(|v| v.to_str().ok()).collect();
    assert!(cookies.contains(&"theme=dark; Path=/review"), "{cookies:?}");
    assert!(!cookies.iter().any(|c| c.contains("theirs") || c.starts_with("themes")), "{cookies:?}");
    let said = res.json();
    assert_eq!((&said["method"], &said["path"], &said["bytes"]), (&json!("POST"), &json!("/review/games/s/1?show=done"), &json!(3)));
    let headers = said["headers"].as_object().unwrap();
    assert_eq!(headers["x-forwarded-for"], "127.0.0.1");
    assert_eq!(headers["x-forwarded-host"], origin.split("://").nth(1).unwrap());
    assert_eq!(headers["x-forwarded-proto"], "http");
    assert_eq!((&headers["cookie"], &headers["next-action"]), (&json!("parallax_session=x"), &json!("abc")));
    for gone in ["x-forwarded-port", "forwarded", "x-middleware-subrequest", "x-secret", "proxy-authorization", "connection"] {
        assert!(!headers.contains_key(gone), "{gone}");
    }

    for path in ["/review", "/review/", "/review/_next/static/a.js"] {
        assert_eq!(app.send(req(Method::GET, path, vec![])).await.json()["path"], path);
    }
    assert_eq!(app.send(req(Method::DELETE, "/review/x", vec![])).await.json()["method"], "DELETE");
    let away = app.send(req(Method::GET, "/review/away", vec![])).await;
    assert_eq!((away.status, away.headers[header::LOCATION].to_str().unwrap()), (StatusCode::TEMPORARY_REDIRECT, "http://elsewhere.invalid/"));
    assert_eq!(app.send(req(Method::POST, "/review", vec![0; (1 << 20) + 1])).await.status, StatusCode::PAYLOAD_TOO_LARGE);
    let mut foreign = req(Method::POST, "/review", vec![]);
    foreign.headers_mut().insert(header::ORIGIN, "http://evil.invalid".parse().unwrap());
    assert_eq!(app.send(foreign).await.status, StatusCode::FORBIDDEN);
    app.finish().await;
    served.abort();
}

#[tokio::test]
async fn without_a_desk_review_says_so_and_a_silent_one_is_a_502() {
    let app = TestApp::new().await;
    let res = app.api(Method::GET, "/review/games", None, None).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert!(res.body.contains("not installed"), "{}", res.body);
    app.finish().await;

    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let app = TestApp::with(&[("PARALLAX_REVIEW_APP", &format!("http://{free}"))]).await;
    let res = app.api(Method::GET, "/review", None, None).await;
    assert_eq!(res.status, StatusCode::BAD_GATEWAY);
    assert!(res.body.contains("not answering") && !res.body.contains(&free.to_string()), "{}", res.body);
    app.finish().await;
}

#[tokio::test]
async fn the_desks_calls_are_counted_by_session_not_by_its_one_address() {
    let app = TestApp::new().await;
    // A token comes back every tenth of a second, so the address is used up again before each request.
    let used_up = || while app.st.limits.check(Bucket::Web, "127.0.0.1").is_ok() {};
    let get = |path: &str, forwarded: bool, cookie: bool| {
        let mut req = Request::builder().uri(path);
        if cookie {
            req = req.header(header::COOKIE, "parallax_session=someone");
        }
        if forwarded {
            req = req.header("x-forwarded-for", "6.6.6.6");
        }
        req.body(Body::empty()).unwrap()
    };
    used_up();
    assert_eq!(app.send(get("/api/programs", false, true)).await.status, StatusCode::UNAUTHORIZED);
    for (path, forwarded, cookie) in [("/api/programs", false, false), ("/api/programs", true, true), ("/me", false, true)] {
        used_up();
        assert_eq!(app.send(get(path, forwarded, cookie)).await.status, StatusCode::TOO_MANY_REQUESTS, "{path} {forwarded} {cookie}");
    }
    app.finish().await;
}

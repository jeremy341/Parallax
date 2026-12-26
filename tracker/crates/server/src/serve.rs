//! The listening loop. axum's own serve sets no timer, so a client could take as long as it liked to send a request
//! and hold its connection, and whatever a handler had set aside for it, for ever.

use std::future::Future;
use std::pin::pin;
use std::time::Duration;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::Router;
use futures_util::StreamExt;
use hyper::body::{Body as _, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::server::graceful::GracefulShutdown;
use tokio::net::TcpListener;
use tokio::time::Instant;
use tower::ServiceExt;

#[derive(Clone, Copy)]
pub struct Limits {
    /// For a request's headers, which also bounds how long an idle kept-alive connection stays open. Longer than a
    /// reverse proxy keeps its own idle connections (Caddy: two minutes), so it never reuses one closed under it.
    pub headers: Duration,
    /// For a request's whole body.
    pub body: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { headers: Duration::from_secs(130), body: Duration::from_secs(150) }
    }
}

/// Serves until `shutdown` resolves, then lets the requests in flight finish.
pub async fn run(listener: TcpListener, router: Router, limits: Limits, shutdown: impl Future<Output = ()>) {
    let mut http = http1::Builder::new();
    http.timer(TokioTimer::new()).header_read_timeout(limits.headers);
    let graceful = GracefulShutdown::new();
    let mut shutdown = pin!(shutdown);
    loop {
        let accepted = tokio::select! {
            accepted = listener.accept() => accepted,
            () = &mut shutdown => break,
        };
        let (stream, peer) = match accepted {
            Ok(accepted) => accepted,
            Err(e) => {
                // Usually out of file descriptors: waiting lets some close instead of spinning.
                tracing::warn!("accept: {e}");
                tokio::time::sleep(Duration::from_secs(1)).await;
                continue;
            }
        };
        let router = router.clone();
        let service = service_fn(move |mut request: hyper::Request<Incoming>| {
            request.extensions_mut().insert(ConnectInfo(peer));
            router.clone().oneshot(request.map(|body| within(body, limits.body)))
        });
        let connection = graceful.watch(http.serve_connection(TokioIo::new(stream), service));
        tokio::spawn(async move {
            if let Err(e) = connection.await {
                tracing::trace!("connection {peer}: {e}");
            }
        });
    }
    drop(listener);
    graceful.shutdown().await;
}

/// The body, failing once `limit` has passed without its end.
fn within(body: Incoming, limit: Duration) -> Body {
    if body.is_end_stream() {
        return Body::new(body);
    }
    let deadline = Instant::now() + limit;
    let data = Body::new(body).into_data_stream();
    Body::from_stream(futures_util::stream::unfold(Some(data), move |data| async move {
        let mut data = data?;
        match tokio::time::timeout_at(deadline, data.next()).await {
            Ok(chunk) => chunk.map(|chunk| (chunk, Some(data))),
            Err(_) => {
                let slow = std::io::Error::new(std::io::ErrorKind::TimedOut, "the request body took too long");
                Some((Err(axum::Error::new(slow)), None))
            }
        }
    }))
}

#[cfg(test)]
mod tests {
    use axum::routing::post;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

    use super::*;

    async fn server() -> std::net::SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let echo = Router::new().route("/", post(|ConnectInfo(peer): ConnectInfo<std::net::SocketAddr>, body: String| async move {
            format!("{} {body}", peer.ip())
        }));
        let limits = Limits { headers: Duration::from_millis(300), body: Duration::from_millis(300) };
        tokio::spawn(run(listener, echo, limits, std::future::pending()));
        addr
    }

    /// Everything the server says until it closes the connection.
    async fn answer(sent: &str) -> String {
        let mut stream = TcpStream::connect(server().await).await.unwrap();
        stream.write_all(sent.as_bytes()).await.unwrap();
        let mut got = Vec::new();
        tokio::time::timeout(Duration::from_secs(10), stream.read_to_end(&mut got)).await.expect("the server closes").unwrap();
        String::from_utf8_lossy(&got).into_owned()
    }

    #[tokio::test]
    async fn a_whole_request_is_answered_with_the_peer_known() {
        let got = answer("POST / HTTP/1.1\r\nhost: x\r\ncontent-length: 5\r\nconnection: close\r\n\r\nhello").await;
        assert!(got.starts_with("HTTP/1.1 200") && got.ends_with("127.0.0.1 hello"), "{got}");
    }

    #[tokio::test]
    async fn headers_that_never_end_close_the_connection() {
        let got = answer("POST / HTTP/1.1\r\nhost: x\r\n").await;
        assert!(!got.contains("200"), "{got}");
    }

    #[tokio::test]
    async fn a_body_that_never_ends_is_refused() {
        let got = answer("POST / HTTP/1.1\r\nhost: x\r\ncontent-length: 50\r\nconnection: close\r\n\r\nhel").await;
        assert!(got.starts_with("HTTP/1.1 400"), "{got}");
    }
}

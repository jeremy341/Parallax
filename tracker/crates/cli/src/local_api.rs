//! Calls to parallaxd's local API. The secret in `local-api.secret` is never sent: see [`parallax_core::local_auth`].

use std::fmt;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use parallax_core::local_auth::{self, Exchange};
use parallax_core::paths::{self, API_PORT};
use reqwest::blocking::Client;
use reqwest::Method;
use serde_json::Value;

#[derive(Debug, PartialEq)]
pub enum Failed {
    NotRunning,
    /// It has no challenge to answer: a parallaxd from before this one.
    Outdated,
    /// It could not show it knows this account's secret.
    Untrusted,
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failed::NotRunning => f.write_str("parallaxd is not running, start it and try again"),
            Failed::Outdated => write!(f, "the running parallaxd is older than this parallax command: run parallax update, or restart parallaxd (port {API_PORT})"),
            Failed::Untrusted => write!(f, "whatever has port {API_PORT} could not show it is your parallaxd, so it was sent nothing. Another account on this computer may be running it"),
        }
    }
}

impl std::error::Error for Failed {}

pub struct Reply {
    pub ok: bool,
    /// Null unless the daemon signed it.
    pub body: Value,
}

pub fn call(method: Method, path: &str, body: Option<&Value>) -> Result<Reply> {
    let file = paths::data_dir().join("local-api.secret");
    call_at(API_PORT, &file, method, path, body)
}

/// Tells parallaxd something for its log. Nothing happens, quickly, when it is not running.
pub fn evidence(body: &Value) -> Result<()> {
    // For trying a command against a parallaxd that is not the running one. The secret is never sent to either.
    let port = std::env::var("PARALLAX_API_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(API_PORT);
    // Refused connections take seconds on Windows.
    std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(300)).map_err(|_| Failed::NotRunning)?;
    let file = paths::data_dir().join("local-api.secret");
    let reply = call_at(port, &file, Method::POST, "/v1/evidence", Some(body))?;
    anyhow::ensure!(reply.ok, "parallaxd did not take it");
    Ok(())
}

fn call_at(
    port: u16,
    secret_file: &Path,
    method: Method,
    path: &str,
    body: Option<&Value>,
) -> Result<Reply> {
    let secret = std::fs::read_to_string(secret_file)
        .with_context(|| format!("reading {}", secret_file.display()))?;
    let secret = secret.trim();
    anyhow::ensure!(
        !secret.is_empty(),
        "local API secret is empty: {}",
        secret_file.display()
    );
    // Localhost only, over plain HTTP: never go through a proxy from the environment, and don't load certificates.
    let client = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .tls_built_in_root_certs(false)
        .timeout(Duration::from_secs(3))
        .build()
        .context("building the http client")?;
    let url = |path: &str| format!("http://127.0.0.1:{port}{path}");

    let client_nonce = parallax_core::loopback::random_state()?;
    let hello = client
        .get(url(local_auth::CHALLENGE_PATH))
        .header(local_auth::CLIENT_NONCE_HEADER, &client_nonce)
        .send()
        .map_err(|_| Failed::NotRunning)?;
    if hello.status().as_u16() == 404 {
        return Err(Failed::Outdated.into());
    }
    let hello: Value = hello
        .error_for_status()
        .and_then(|r| r.json())
        .map_err(|_| Failed::Untrusted)?;
    let nonce = hello["nonce"]
        .as_str()
        .filter(|n| local_auth::well_formed_nonce(n))
        .ok_or(Failed::Untrusted)?;
    let proof = hello["proof"].as_str().ok_or(Failed::Untrusted)?;
    if !local_auth::same(
        proof,
        &local_auth::server_proof(secret, &client_nonce, nonce),
    ) {
        return Err(Failed::Untrusted.into());
    }

    let exchange = Exchange {
        nonce,
        client_nonce: &client_nonce,
    };
    let bytes = body
        .map(serde_json::to_vec)
        .transpose()?
        .unwrap_or_default();
    let mut request = client
        .request(method.clone(), url(path))
        .header(local_auth::NONCE_HEADER, nonce)
        .header(local_auth::CLIENT_NONCE_HEADER, &client_nonce)
        .header(
            local_auth::AUTH_HEADER,
            exchange.sign(secret, method.as_str(), path, &bytes),
        )
        .header("X-Parallax-Client", "cli");
    if body.is_some() {
        request = request
            .header("Content-Type", "application/json")
            .body(bytes);
    }
    let res = request.send().map_err(|_| Failed::NotRunning)?;
    let status = res.status();
    let proof = res
        .headers()
        .get(local_auth::PROOF_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let text = res.bytes().map_err(|_| Failed::NotRunning)?;
    let signed = proof.is_some_and(|p| {
        local_auth::same(&p, &exchange.reply_proof(secret, status.as_u16(), &text))
    });
    // An unsigned refusal only ever fails the command; an unsigned success is never believed.
    if status.is_success() && !signed {
        return Err(Failed::Untrusted.into());
    }
    let body = if signed {
        serde_json::from_slice(&text).unwrap_or(Value::Null)
    } else {
        Value::Null
    };
    Ok(Reply {
        ok: status.is_success(),
        body,
    })
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;

    use super::*;

    const SECRET: &str = "0b5f1c2d-3e4f-4a5b-8c6d-7e8f9a0b1c2d";

    /// Whatever holds the port without knowing the secret, answering every request the same way.
    fn holder(status: u16, body: &'static str) -> (u16, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, seen) = mpsc::channel();
        thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut head = Vec::new();
                let mut chunk = [0u8; 1024];
                while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                    match stream.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => head.extend_from_slice(&chunk[..n]),
                    }
                }
                let _ = tx.send(String::from_utf8_lossy(&head).into_owned());
                let _ = stream.write_all(format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
            }
        });
        (port, seen)
    }

    #[test]
    fn the_secret_is_never_sent_and_nothing_follows_a_failed_challenge() {
        let dir =
            std::env::temp_dir().join(format!("parallax-cli-local-api-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("local-api.secret");
        std::fs::write(&file, SECRET).unwrap();
        for (status, body, expected) in [
            (404, r#"{"error":"not found"}"#, Failed::Outdated),
            (
                200,
                r#"{"nonce":"aaaaaaaaaaaaaaaaaaaa","proof":"00"}"#,
                Failed::Untrusted,
            ),
            (200, "{}", Failed::Untrusted),
        ] {
            let (port, seen) = holder(status, body);
            let error = call_at(
                port,
                &file,
                Method::POST,
                "/v1/pause",
                Some(&serde_json::json!({ "minutes": 5 })),
            )
            .err()
            .unwrap();
            assert_eq!(
                error.downcast_ref::<Failed>(),
                Some(&expected),
                "{status} {body}"
            );
            let requests: Vec<String> = seen.try_iter().collect();
            assert_eq!(requests.len(), 1, "only the challenge");
            assert!(
                requests[0].starts_with("GET /v1/challenge "),
                "{}",
                requests[0]
            );
            assert!(!requests[0].contains(SECRET));
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

//! The server's proof endpoints, passed on for the desktop app, so that the device token and the connection to the
//! server stay here. `api.rs` has checked the caller before anything gets this far.

use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use parallax_core::account::{self, Account};
use reqwest::header::{CONTENT_TYPE, RETRY_AFTER};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{json, Value};

pub const PICTURE_BYTES: usize = 4 * 1024 * 1024;
/// Each call holds one of the local API's few threads while the server answers.
const AT_ONCE: usize = 2;
const TIMEOUT: Duration = Duration::from_secs(25);
const MAX_ANSWER: u64 = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call {
    List,
    Set,
    Picture { id: i64, at_ms: i64 },
    Send { id: i64 },
    Withdraw { id: i64 },
}

/// The call a local path names, and the method it takes.
pub fn route(path: &str, method: &str) -> Option<(Call, &'static str)> {
    let number = |text: &str| text.bytes().all(|b| b.is_ascii_digit()).then(|| text.parse::<i64>().ok()).flatten();
    let rest = path.strip_prefix("/v1/proof")?;
    if rest.is_empty() {
        return Some(if method == "POST" { (Call::Set, "POST") } else { (Call::List, "GET") });
    }
    let mut parts = rest.strip_prefix('/')?.split('/');
    let id = number(parts.next()?)?;
    let call = match (parts.next()?, parts.next()) {
        ("send", None) => Call::Send { id },
        ("withdraw", None) => Call::Withdraw { id },
        ("pictures", Some(at_ms)) => Call::Picture { id, at_ms: number(at_ms)? },
        _ => return None,
    };
    parts.next().is_none().then_some((call, "POST"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Switch {
    on: bool,
}

pub struct Proof {
    /// Where the account is. None in tests that have no server.
    dir: Option<PathBuf>,
    running: AtomicUsize,
}

impl Proof {
    pub fn new(dir: Option<PathBuf>) -> Proof {
        Proof { dir, running: AtomicUsize::new(0) }
    }

    /// The status and body of the answer to the app.
    pub fn answer(&self, call: Call, body: &[u8]) -> (u16, Value) {
        let body = match call {
            Call::Set => match serde_json::from_slice::<Switch>(body) {
                Ok(switch) => json!({ "on": switch.on }).to_string().into_bytes(),
                Err(e) => return (400, json!({ "error": format!("invalid body: {e}") })),
            },
            Call::Picture { .. } if !body.starts_with(&[0xff, 0xd8, 0xff]) => {
                return (415, json!({ "error": "a picture must be JPEG" }))
            }
            _ => body.to_vec(),
        };
        let Some(account) = self.dir.as_deref().and_then(account::load) else {
            return signed_out(call);
        };
        if self.running.fetch_add(1, Ordering::SeqCst) >= AT_ONCE {
            self.running.fetch_sub(1, Ordering::SeqCst);
            return (429, json!({ "error": "busy", "retry_after": 2 }));
        }
        let answer = ask(&account, call, body);
        self.running.fetch_sub(1, Ordering::SeqCst);
        answer
    }
}

fn signed_out(call: Call) -> (u16, Value) {
    match call {
        Call::List | Call::Set => (200, json!({ "state": "signed_out" })),
        _ => (401, json!({ "error": "signed_out" })),
    }
}

fn offline() -> (u16, Value) {
    (502, json!({ "error": "offline" }))
}

fn ask(account: &Account, call: Call, body: Vec<u8>) -> (u16, Value) {
    let (method, path, content_type) = match call {
        Call::List => (Method::GET, String::new(), None),
        Call::Set => (Method::PUT, String::new(), Some("application/json")),
        Call::Picture { id, at_ms } => (Method::PUT, format!("/{id}/pictures/{at_ms}"), Some("image/jpeg")),
        // Only what the app sent: it says which Send text the person saw, and this computer must not say it for them.
        Call::Send { id } => (Method::POST, format!("/{id}/send"), (!body.is_empty()).then_some("application/json")),
        Call::Withdraw { id } => (Method::DELETE, format!("/{id}/pictures"), None),
    };
    // Never follows a redirect: pictures and the token go to the server signed in to and nowhere else.
    let Ok(client) = crate::http::direct(&account.server) else {
        return offline();
    };
    let url = format!("{}/api/v1/proof{path}", account.server.trim_end_matches('/'));
    let mut request = client.request(method, url).bearer_auth(&account.token).timeout(TIMEOUT);
    if let Some(content_type) = content_type {
        request = request.header(CONTENT_TYPE, content_type).body(body);
    }
    let Ok(response) = request.send() else {
        return offline();
    };
    let status = response.status().as_u16();
    let retry_after = response.headers().get(RETRY_AFTER).and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
    let mut text = Vec::new();
    if response.take(MAX_ANSWER).read_to_end(&mut text).is_err() {
        return offline();
    }
    let reply: Value = serde_json::from_slice(&text).unwrap_or_default();
    let is_switch = matches!(call, Call::List | Call::Set);
    match status {
        200 if call == Call::List && !(reply["on"].is_boolean() && reply["requests"].is_array()) => {
            (200, json!({ "state": "unsupported" }))
        }
        200 => {
            let mut reply = if reply.is_object() { reply } else { json!({}) };
            reply["state"] = json!("ok");
            (200, reply)
        }
        401 => signed_out(call),
        // An older server, or one that asks for no proof.
        404 if is_switch => (200, json!({ "state": "unsupported" })),
        429 | 503 => (status, json!({ "error": "busy", "retry_after": retry_after.unwrap_or(30) })),
        400..=499 | 507 => (status, json!({ "error": reply["error"].as_str().unwrap_or("refused") })),
        _ => offline(),
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};
    use std::thread;

    use super::*;

    /// (request line, authorization, content type, body)
    type Seen = Arc<Mutex<Vec<(String, String, String, Vec<u8>)>>>;

    fn read(stream: &mut TcpStream) -> Option<(String, String, String, Vec<u8>)> {
        let mut bytes = Vec::new();
        let mut buf = [0u8; 4096];
        let head_end = loop {
            let n = stream.read(&mut buf).ok()?;
            if n == 0 {
                return None;
            }
            bytes.extend_from_slice(&buf[..n]);
            if let Some(at) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                break at + 4;
            }
        };
        let head = String::from_utf8_lossy(&bytes[..head_end]).into_owned();
        let header = |name: &str| {
            let found = head.lines().find_map(|line| {
                let (key, value) = line.split_once(':')?;
                key.eq_ignore_ascii_case(name).then(|| value.trim().to_string())
            });
            found.unwrap_or_default()
        };
        let length: usize = header("content-length").parse().unwrap_or(0);
        while bytes.len() - head_end < length {
            let n = stream.read(&mut buf).ok()?;
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&buf[..n]);
        }
        let line = head.lines().next()?.trim_end_matches(" HTTP/1.1").to_string();
        Some((line, header("authorization"), header("content-type"), bytes[head_end..].to_vec()))
    }

    /// A server that answers every request with what `reply` makes of its first line: (status, extra header, body).
    fn server(reply: fn(&str) -> (u16, &'static str, &'static str)) -> (String, Seen) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen = Seen::default();
        let log = seen.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let Some(request) = read(&mut stream) else { continue };
                let (status, header, body) = reply(&request.0);
                log.lock().unwrap().push(request);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n{header}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (url, seen)
    }

    fn signed_in(name: &str, server: &str) -> (Proof, PathBuf) {
        let dir = std::env::temp_dir().join(format!("parallax-proof-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let account = Account { server: server.to_string(), token: "device-token".into(), username: "sample".into() };
        account::save(&dir, &account).unwrap();
        (Proof::new(Some(dir.clone())), dir)
    }

    const JPEG: &[u8] = &[0xff, 0xd8, 0xff, 1, 2, 3];

    #[test]
    fn paths_name_one_call_each() {
        assert_eq!(route("/v1/proof", "GET"), Some((Call::List, "GET")));
        assert_eq!(route("/v1/proof", "POST"), Some((Call::Set, "POST")));
        assert_eq!(route("/v1/proof/7/send", "POST"), Some((Call::Send { id: 7 }, "POST")));
        assert_eq!(route("/v1/proof/7/withdraw", "POST"), Some((Call::Withdraw { id: 7 }, "POST")));
        assert_eq!(route("/v1/proof/7/pictures/90", "POST"), Some((Call::Picture { id: 7, at_ms: 90 }, "POST")));
        for path in ["/v1/proofs", "/v1/proof/", "/v1/proof/x/send", "/v1/proof/-1/send", "/v1/proof/7", "/v1/proof/7/send/9", "/v1/proof/7/pictures/..", "/v1/proof/7/pictures/1/2"] {
            assert_eq!(route(path, "POST"), None, "{path}");
        }
    }

    #[test]
    fn calls_reach_the_server_with_the_device_token() {
        let (url, seen) = server(|line| match line {
            "GET /api/v1/proof" => (200, "", r#"{"on":true,"requests":[{"id":7}]}"#),
            _ => (200, "", r#"{"pictures":1}"#),
        });
        let (proof, dir) = signed_in("calls", &url);
        let (status, list) = proof.answer(Call::List, b"");
        assert_eq!((status, &list["state"], &list["requests"][0]["id"]), (200, &json!("ok"), &json!(7)));
        assert_eq!(proof.answer(Call::Set, br#"{"on":false}"#).0, 200);
        assert_eq!(proof.answer(Call::Picture { id: 7, at_ms: 90 }, JPEG).0, 200);
        assert_eq!(proof.answer(Call::Send { id: 7 }, br#"{"terms":1}"#).0, 200);
        assert_eq!(proof.answer(Call::Withdraw { id: 7 }, b"").0, 200);

        let seen = seen.lock().unwrap();
        let lines: Vec<&str> = seen.iter().map(|r| r.0.as_str()).collect();
        assert_eq!(
            lines,
            [
                "GET /api/v1/proof",
                "PUT /api/v1/proof",
                "PUT /api/v1/proof/7/pictures/90",
                "POST /api/v1/proof/7/send",
                "DELETE /api/v1/proof/7/pictures"
            ]
        );
        assert!(seen.iter().all(|r| r.1 == "Bearer device-token"));
        assert_eq!((seen[2].2.as_str(), seen[2].3.as_slice()), ("image/jpeg", JPEG));
        assert_eq!((seen[3].2.as_str(), seen[3].3.as_slice()), ("application/json", br#"{"terms":1}"#.as_slice()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn anything_but_a_jpeg_and_a_switch_stays_here() {
        let (url, seen) = server(|_| (200, "", "{}"));
        let (proof, dir) = signed_in("refused", &url);
        assert_eq!(proof.answer(Call::Picture { id: 1, at_ms: 1 }, b"\x89PNG").0, 415);
        assert_eq!(proof.answer(Call::Set, br#"{"on":true,"more":1}"#).0, 400);
        assert!(seen.lock().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn what_the_server_says_comes_back_in_few_words() {
        let (url, _) = server(|line| match line {
            "GET /api/v1/proof" => (404, "", "not found"),
            "POST /api/v1/proof/1/send" => (409, "", r#"{"error":"add at least two pictures first"}"#),
            "POST /api/v1/proof/2/send" => (429, "Retry-After: 12\r\n", r#"{"error":"rate_limited"}"#),
            "POST /api/v1/proof/3/send" => (401, "", "{}"),
            "POST /api/v1/proof/4/send" => (302, "Location: http://127.0.0.1:9/\r\n", ""),
            _ => (500, "", ""),
        });
        let (proof, dir) = signed_in("errors", &url);
        assert_eq!(proof.answer(Call::List, b""), (200, json!({ "state": "unsupported" })));
        assert_eq!(proof.answer(Call::Send { id: 1 }, b""), (409, json!({ "error": "add at least two pictures first" })));
        assert_eq!(proof.answer(Call::Send { id: 2 }, b""), (429, json!({ "error": "busy", "retry_after": 12 })));
        assert_eq!(proof.answer(Call::Send { id: 3 }, b""), (401, json!({ "error": "signed_out" })));
        assert_eq!(proof.answer(Call::Send { id: 4 }, b""), offline());
        assert_eq!(proof.answer(Call::Send { id: 5 }, b""), offline());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn without_an_account_or_a_server_it_says_so() {
        assert_eq!(Proof::new(None).answer(Call::List, b""), (200, json!({ "state": "signed_out" })));
        assert_eq!(Proof::new(None).answer(Call::Send { id: 1 }, b"").0, 401);
        // Nothing listens there.
        let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let (proof, dir) = signed_in("offline", &format!("http://{closed}"));
        assert_eq!(proof.answer(Call::List, b""), offline());
        let _ = std::fs::remove_dir_all(dir);
    }
}

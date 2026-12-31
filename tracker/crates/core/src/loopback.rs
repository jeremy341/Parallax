//! Where a browser sign-in comes back to: a listener on 127.0.0.1 that lives only while the sign-in runs. A visit counts
//! only on the expected path, with the expected state and Host (so a page that rebinds a name to 127.0.0.1 gets nowhere),
//! and the browser waits on its answer until the caller says where to send it next.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{bail, Result};
use base64::Engine;

#[derive(Debug)]
pub struct TimedOut;

impl std::fmt::Display for TimedOut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("nothing came back from the browser in time")
    }
}

impl std::error::Error for TimedOut {}

pub struct Loopback {
    listener: TcpListener,
    port: u16,
}

pub struct Visit {
    query: HashMap<String, String>,
    stream: TcpStream,
}

const MAX_REQUEST: usize = 16 * 1024;

pub fn random_state() -> Result<String> {
    let mut b = [0u8; 24];
    getrandom::fill(&mut b).map_err(|e| anyhow::anyhow!("os random: {e}"))?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b))
}

impl Loopback {
    pub fn bind() -> Result<Loopback> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        Ok(Loopback { listener, port })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    /// The first visit to `path` carrying `state`. Anything else gets a short answer and the wait goes on. Each
    /// connection is read on its own thread: browsers open spare connections that send nothing, and one of those must not
    /// hold up the real request behind it.
    pub fn wait(&self, path: &str, state: &str, timeout: Duration) -> Result<Visit> {
        let deadline = Instant::now() + timeout;
        let (tx, rx) = mpsc::channel();
        loop {
            loop {
                match self.listener.accept() {
                    Ok((stream, _)) => {
                        let (tx, path, state, port) =
                            (tx.clone(), path.to_string(), state.to_string(), self.port);
                        thread::spawn(move || {
                            if let Some(v) = visit(stream, port, &path, &state) {
                                let _ = tx.send(v);
                            }
                        });
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(e) => return Err(e.into()),
                }
            }
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(v) => return Ok(v),
                Err(_) if Instant::now() > deadline => return Err(TimedOut.into()),
                Err(_) => {}
            }
        }
    }
}

fn visit(mut stream: TcpStream, port: u16, path: &str, state: &str) -> Option<Visit> {
    let _ = stream.set_nonblocking(false);
    let deadline = Instant::now() + Duration::from_secs(10);
    let Ok(head) = read_head(&mut stream, deadline) else {
        return None;
    };
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (method, target) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    let host = lines
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.trim().eq_ignore_ascii_case("host"))
        .map(|(_, v)| v.trim());
    let Ok(url) = reqwest::Url::parse(&format!("http://127.0.0.1{target}")) else {
        answer(&mut stream, "400 Bad Request", "");
        return None;
    };
    if method != "GET" || url.path() != path || host != Some(format!("127.0.0.1:{port}").as_str()) {
        answer(&mut stream, "404 Not Found", "");
        return None;
    }
    let query: HashMap<String, String> = url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if query.get("state").map(String::as_str) != Some(state) {
        answer(
            &mut stream,
            "400 Bad Request",
            &page(
                "This link is from another sign-in",
                "Go back to your terminal, it has the one to use.",
            ),
        );
        return None;
    }
    Some(Visit { query, stream })
}

impl Visit {
    /// Our end of the connection and the browser's, by port.
    pub fn ends(&self) -> Option<(u16, u16)> {
        Some((self.stream.local_addr().ok()?.port(), self.stream.peer_addr().ok()?.port()))
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.query.get(key).map(String::as_str)
    }

    pub fn redirect(mut self, to: &str) {
        let head = format!(
            "HTTP/1.1 303 See Other\r\nLocation: {to}\r\nCache-Control: no-store\r\nContent-Security-Policy: frame-ancestors 'none'\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        let _ = self.stream.write_all(head.as_bytes());
    }

    pub fn show(mut self, heading: &str, text: &str) {
        answer(&mut self.stream, "200 OK", &page(heading, text));
    }
}

fn read_head(stream: &mut TcpStream, deadline: Instant) -> Result<String> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            if i + 4 > MAX_REQUEST {
                bail!("request too large");
            }
            return Ok(String::from_utf8_lossy(&buf[..i]).into_owned());
        }
        if buf.len() >= MAX_REQUEST {
            bail!("request too large");
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            bail!("request timed out");
        }
        stream.set_read_timeout(Some(remaining))?;
        let size = (MAX_REQUEST - buf.len()).min(chunk.len());
        match stream.read(&mut chunk[..size])? {
            0 => bail!("closed early"),
            n => buf.extend_from_slice(&chunk[..n]),
        }
    }
}

fn answer(stream: &mut TcpStream, status: &str, body: &str) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
}

/// The look of the page the browser is left on. It may not load anything, so the style is inline and nothing runs.
const STYLE: &str = "*{box-sizing:border-box}\
body{margin:0;min-height:100vh;display:flex;flex-wrap:wrap;align-items:center;justify-content:center;gap:48px 7vw;\
padding:40px 7vw;background:#d9702f;color:#111;font:500 19px/1.45 system-ui,sans-serif;overflow:hidden}\
main{max-width:30rem}\
h1{margin:0 0 20px;color:#fffaf6;font-size:clamp(40px,6vw,76px);font-weight:800;line-height:1;letter-spacing:-.045em}\
p{margin:0}\
svg{width:min(60vw,340px);overflow:visible}\
h1,p{animation:rise .55s cubic-bezier(.23,1,.32,1) both}p{animation-delay:80ms}\
.d rect{animation:fly .9s cubic-bezier(.23,1,.32,1) both;animation-delay:var(--d)}\
.d{animation:out 1ms 1.35s forwards}\
.s{opacity:0;animation:in .2s ease-out 1.15s forwards}\
@keyframes fly{from{opacity:0;transform:translate(var(--x),var(--y))}}\
@keyframes rise{from{opacity:0;transform:translateY(18px)}}\
@keyframes in{to{opacity:1}}@keyframes out{to{visibility:hidden}}\
@media (prefers-reduced-motion:reduce){h1,p{animation:none}.d{display:none}.s{opacity:1;animation:none}}";

// The logo (brand/parallax-mark.svg), in the colours it takes on orange: the back square, the front one, and their
// overlap.
const INKS: [&str; 3] = ["#111", "#fffaf6", "#935025"];
const SOLID: &str = "<rect x=\"6\" y=\"6\" width=\"38\" height=\"38\" rx=\"10\" fill=\"#111\"/>\
<rect x=\"20\" y=\"20\" width=\"38\" height=\"38\" rx=\"10\" fill=\"#fffaf6\"/>\
<path fill=\"#935025\" d=\"M30 20h14v14a10 10 0 0 1-10 10H20V30a10 10 0 0 1 10-10z\"/>";

/// Whether a point is on one of the logo's squares, 38 units wide with corners of radius 10.
fn on_square(at: f32, x: f32, y: f32) -> bool {
    if x < at || x > at + 38.0 || y < at || y > at + 38.0 {
        return false;
    }
    let dx = x - x.clamp(at + 10.0, at + 28.0);
    let dy = y - y.clamp(at + 10.0, at + 28.0);
    dx * dx + dy * dy <= 100.0
}

/// The logo, assembled from dots that fly in and then give way to the clean shapes.
fn mark() -> String {
    const CELLS: u32 = 16;
    const STEP: f32 = 52.0 / CELLS as f32;
    let mut dots: [String; 3] = Default::default();
    let mut n: u32 = 0;
    for row in 0..CELLS {
        for col in 0..CELLS {
            let (x, y) = (6.0 + col as f32 * STEP, 6.0 + row as f32 * STEP);
            let (cx, cy) = (x + STEP / 2.0, y + STEP / 2.0);
            let ink = match (on_square(6.0, cx, cy), on_square(20.0, cx, cy)) {
                (true, true) => 2,
                (false, true) => 1,
                (true, false) => 0,
                _ => continue,
            };
            n += 1;
            // A fixed scatter: the same dots start in the same places every time.
            let seed = n.wrapping_mul(2_654_435_761);
            let (dx, dy, delay) = ((seed >> 8) % 61, (seed >> 16) % 49, (seed >> 24) % 40);
            dots[ink].push_str(&format!(
                "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"3.3\" height=\"3.3\" style=\"--x:{}px;--y:{}px;--d:{}ms\"/>",
                dx as i32 - 30,
                dy as i32 - 24,
                delay * 10
            ));
        }
    }
    let dots: String = INKS
        .iter()
        .zip(dots)
        .map(|(fill, rects)| format!("<g fill=\"{fill}\">{rects}</g>"))
        .collect();
    format!("<svg viewBox=\"6 6 52 52\" aria-hidden=\"true\"><g class=d>{dots}</g><g class=s>{SOLID}</g></svg>")
}

fn page(heading: &str, text: &str) -> String {
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    format!(
        "<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><title>Parallax</title>\
         <style>{STYLE}</style><body><main><h1>{}</h1><p>{}</p></main>{}</body></html>",
        esc(heading),
        esc(text),
        mark()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn send(port: u16, head: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(head.as_bytes()).unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    }

    fn get(port: u16, target: &str) -> String {
        send(
            port,
            &format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"),
        )
    }

    #[test]
    fn only_the_right_path_and_state_count() {
        let lb = Loopback::bind().unwrap();
        let port = lb.port();
        let browser = thread::spawn(move || {
            let favicon = get(port, "/favicon.ico");
            let other_state = get(port, "/callback?code=x&state=nope");
            let rebound = send(
                port,
                "GET /callback?code=x&state=good HTTP/1.1\r\nHost: evil.example:80\r\n\r\n",
            );
            let post = send(
                port,
                &format!(
                    "POST /callback?code=x&state=good HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"
                ),
            );
            let ok = get(port, "/callback?code=kg_1%2B2&state=good");
            (favicon, other_state, rebound, post, ok)
        });
        let v = lb
            .wait("/callback", "good", Duration::from_secs(10))
            .unwrap();
        assert_eq!(v.get("code"), Some("kg_1+2"));
        v.redirect("https://parallax.example/me?connected=1");
        let (favicon, other_state, rebound, post, ok) = browser.join().unwrap();
        assert!(favicon.starts_with("HTTP/1.1 404"), "{favicon}");
        assert!(
            other_state.starts_with("HTTP/1.1 400") && other_state.contains("another sign-in"),
            "{other_state}"
        );
        assert!(rebound.starts_with("HTTP/1.1 404"), "{rebound}");
        assert!(post.starts_with("HTTP/1.1 404"), "{post}");
        assert!(
            ok.starts_with("HTTP/1.1 303")
                && ok.contains("\r\nLocation: https://parallax.example/me?connected=1\r\n"),
            "{ok}"
        );
    }

    #[test]
    fn a_spare_connection_that_sends_nothing_does_not_hold_up_the_real_one() {
        let lb = Loopback::bind().unwrap();
        let port = lb.port();
        let started = Instant::now();
        let browser = thread::spawn(move || {
            let _spare = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let _another = TcpStream::connect(("127.0.0.1", port)).unwrap();
            thread::sleep(Duration::from_millis(100));
            get(port, "/callback?code=c&state=s")
        });
        let v = lb.wait("/callback", "s", Duration::from_secs(10)).unwrap();
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "{:?}",
            started.elapsed()
        );
        v.redirect("https://parallax.example/me");
        assert!(browser.join().unwrap().starts_with("HTTP/1.1 303"));
    }

    #[test]
    fn pages_are_escaped() {
        let lb = Loopback::bind().unwrap();
        let port = lb.port();
        let browser = thread::spawn(move || get(port, "/done?state=s"));
        lb.wait("/done", "s", Duration::from_secs(10))
            .unwrap()
            .show("Fine", "<script>x</script> & more");
        let out = browser.join().unwrap();
        assert!(
            out.contains("&lt;script&gt;x&lt;/script&gt; &amp; more") && !out.contains("<script>"),
            "{out}"
        );
    }

    #[test]
    fn waiting_ends() {
        let lb = Loopback::bind().unwrap();
        let err = lb
            .wait("/callback", "s", Duration::from_millis(200))
            .err()
            .unwrap();
        assert!(err.downcast_ref::<TimedOut>().is_some());
    }

    #[test]
    fn a_slow_header_has_one_total_deadline() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let writer = thread::spawn(move || {
            let mut client = TcpStream::connect(addr).unwrap();
            for _ in 0..20 {
                if client.write_all(b"x").is_err() {
                    break;
                }
                thread::sleep(Duration::from_millis(20));
            }
        });
        let (mut server, _) = listener.accept().unwrap();
        let started = Instant::now();
        assert!(read_head(&mut server, started + Duration::from_millis(120)).is_err());
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "{:?}",
            started.elapsed()
        );
        writer.join().unwrap();
    }

    #[test]
    fn a_header_over_the_limit_is_rejected() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let writer = thread::spawn(move || {
            let mut client = TcpStream::connect(addr).unwrap();
            let header = format!(
                "GET /{} HTTP/1.1\r\nHost: localhost\r\n\r\n",
                "x".repeat(MAX_REQUEST)
            );
            let _ = client.write_all(header.as_bytes());
        });
        let (mut server, _) = listener.accept().unwrap();
        let error = read_head(&mut server, Instant::now() + Duration::from_secs(2)).unwrap_err();
        assert!(error.to_string().contains("request too large"), "{error}");
        writer.join().unwrap();
    }

    #[test]
    fn states_are_random_and_url_safe() {
        let (a, b) = (random_state().unwrap(), random_state().unwrap());
        assert_ne!(a, b);
        assert_eq!(a.len(), 32);
        assert!(a
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'));
    }

    #[test]
    fn error_and_redirect_pages_have_security_headers() {
        let lb = Loopback::bind().unwrap();
        let port = lb.port();
        let browser = thread::spawn(move || {
            let bad_state = get(port, "/callback?code=x&state=nope");
            let ok = get(port, "/callback?code=ok&state=good");
            (bad_state, ok)
        });
        let v = lb
            .wait("/callback", "good", Duration::from_secs(10))
            .unwrap();
        v.redirect("https://parallax.example/me?connected=1");
        let (bad_state, ok) = browser.join().unwrap();
        for resp in [&bad_state, &ok] {
            let lower = resp.to_lowercase();
            assert!(lower.contains("x-frame-options: deny"), "{resp}");
            assert!(lower.contains("referrer-policy: no-referrer"), "{resp}");
            assert!(lower.contains("x-content-type-options: nosniff"), "{resp}");
            assert!(lower.contains("frame-ancestors 'none'"), "{resp}");
        }
    }
}

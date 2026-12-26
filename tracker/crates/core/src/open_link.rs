//! Opens a link that carries a sign-in code or state without putting it on a command line, which on Linux and macOS
//! every user of the computer can read. Whoever reads a pairing code can approve it for their own account and get this
//! computer's uploads.
//!
//! On macOS AppleScript reads the link from a pipe. On Linux the browser is given a one-time address on 127.0.0.1
//! instead, which forwards only a browser running as this user (or root) to the link.

/// A web link that can go into a header or a script as it is.
pub fn is_web_link(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://"))
        && !url
            .chars()
            .any(|c| c.is_control() || matches!(c, ' ' | '"' | '\\'))
}

#[cfg(unix)]
fn refused() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, "not a web link")
}

/// The returned program ends once the link is handed over.
#[cfg(target_os = "macos")]
pub fn open(url: &str) -> std::io::Result<std::process::Child> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    if !is_web_link(url) {
        return Err(refused());
    }
    let mut child = Command::new("/usr/bin/osascript")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        writeln!(stdin, "open location \"{url}\"")?;
    }
    Ok(child)
}

/// The returned program ends once the browser has the one-time address. The address works for ten minutes.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn open(url: &str) -> std::io::Result<std::process::Child> {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use crate::loopback::{random_state, Loopback};

    if !is_web_link(url) {
        return Err(refused());
    }
    let io = |e: anyhow::Error| std::io::Error::other(e.to_string());
    let loopback = Loopback::bind().map_err(io)?;
    let once = random_state().map_err(io)?;
    let address = loopback.url(&format!("/open?state={once}"));
    let to = url.to_string();
    std::thread::Builder::new().name("open-link".into()).spawn(move || {
        let end = Instant::now() + Duration::from_secs(600);
        while let Ok(visit) = loopback.wait("/open", &once, end.saturating_duration_since(Instant::now())) {
            if visit.ends().is_some_and(|(ours, theirs)| this_users_socket(&socket_table(), ours, theirs)) {
                return visit.redirect(&to);
            }
            visit.show("This browser couldn't be checked", "Parallax only passes a sign-in on to your own browser. Open the link your terminal printed instead.");
        }
    })?;
    Command::new("xdg-open")
        .arg(address)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

#[cfg(all(unix, not(target_os = "macos")))]
fn socket_table() -> String {
    ["/proc/net/tcp", "/proc/net/tcp6"]
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .collect()
}

/// Whether the far end of a connection on 127.0.0.1, from our port `ours` to theirs, belongs to the user our end does,
/// or to root (WSL forwards a Windows browser as root). Read from Linux's table of sockets.
#[cfg(any(test, all(unix, not(target_os = "macos"))))]
fn this_users_socket(table: &str, ours: u16, theirs: u16) -> bool {
    // 127.0.0.1, plain and as a mapped IPv6 address.
    const LOCAL: [&str; 2] = ["0100007F", "0000000000000000FFFF00000100007F"];
    let owner = |from: u16, to: u16| {
        table.lines().find_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let is = |field: &str, port: u16| {
                field.split_once(':').is_some_and(|(ip, p)| {
                    LOCAL.contains(&ip) && u16::from_str_radix(p, 16) == Ok(port)
                })
            };
            // Only an established connection: a closed one's row says root.
            (fields.len() > 7 && is(fields[1], from) && is(fields[2], to) && fields[3] == "01")
                .then(|| fields[7].parse::<u32>().ok())?
        })
    };
    matches!((owner(ours, theirs), owner(theirs, ours)), (Some(us), Some(them)) if them == us || them == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As Linux wrote it, with the listener's row and both ends of one connection.
    const TABLE: &str = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   2: 0100007F:A455 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 1399754 1 0000000000000000 100 0 0 10 0
   4: 0100007F:D676 0100007F:A455 01 00000000:00000000 00:00000000 00000000  1000        0 1399755 2 0000000000000000 20 0 0 10 -1
   5: 0100007F:A455 0100007F:D676 01 00000000:00000000 00:00000000 00000000  1000        0 1399756 1 0000000000000000 20 0 0 10 -1
";

    #[test]
    fn only_this_users_browser_or_roots_is_sent_on() {
        let (ours, theirs) = (0xA455, 0xD676);
        assert!(this_users_socket(TABLE, ours, theirs));
        let as_user = |uid: &str| {
            TABLE.replace(
                "00000000  1000        0 1399755",
                &format!("00000000  {uid}        0 1399755"),
            )
        };
        assert!(
            !this_users_socket(&as_user("1001"), ours, theirs),
            "another user"
        );
        assert!(this_users_socket(&as_user("0"), ours, theirs), "root");
        assert!(
            !this_users_socket(TABLE, ours, theirs + 1),
            "no such connection"
        );
        let closed = TABLE.replace(
            "A455 01 00000000:00000000 00:00000000 00000000  1000",
            "A455 06 00000000:00000000 00:00000000 00000000  0",
        );
        assert!(
            !this_users_socket(&closed, ours, theirs),
            "a closed connection's row says nothing"
        );
        assert!(!this_users_socket("", ours, theirs));
    }

    #[test]
    fn only_plain_web_links_are_opened() {
        assert!(is_web_link(
            "https://parallax.example/device?code=ABCD-EFGH&state=x_y"
        ));
        for bad in [
            "file:///etc/passwd",
            "parallax.example",
            "https://x/\r\nSet-Cookie: a",
            "https://x/\"; do shell script \"id",
            "https://x/a b",
        ] {
            assert!(!is_web_link(bad), "{bad:?}");
        }
    }
}

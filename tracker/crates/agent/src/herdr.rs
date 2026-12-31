//! herdr is a terminal multiplexer for agents: what a window shows runs under herdr's server, so the window's own
//! processes say neither the project nor the agent. Its socket API does. **Untested against the real app**: written from
//! its source and tried only against a fake server.
//!
//! Source: github.com/ogulcancelik/herdr at fc0f99a5c54e40e60270c4f91c20ebaef03bb924.
//! - One JSON line each way (`src/api/client.rs` `write_request`). Request: `id`, `method`, `params`
//!   (`src/api/schema.rs`, `src/api/schema/operations.rs`). Reply: `id`, then `result` tagged `pane_current`
//!   (`src/api/schema/response.rs`) holding a `PaneInfo` (`src/api/schema/panes.rs`).
//! - `pane.current` without a caller pane is the focused pane of the active workspace (`src/app/api/panes.rs`
//!   `handle_pane_current`, `resolve_optional_pane`).
//! - Socket: `src/session.rs` `active_api_socket_path`, `src/config/io.rs` `config_dir`. On Windows the pipe is
//!   `\\.\pipe\` and that whole path (`src/ipc.rs`, `src/platform/windows.rs`).
//!
//! `HERDR_SOCKET_PATH`, `HERDR_SESSION` and `XDG_CONFIG_HOME` are read from parallaxd's environment; one set only in the
//! window's own shell is not seen.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde_json::Value;

const TIMEOUT: Duration = Duration::from_millis(300);
const MAX_REPLY: u64 = 64 * 1024;
const MAX_WAITING: usize = 4;
pub const REQUEST: &str = "{\"id\":\"parallax\",\"method\":\"pane.current\",\"params\":{}}\n";

/// Where the panes of a window running `herdr` are.
#[derive(Debug, PartialEq)]
pub enum Launch {
    /// This computer's server, for the named session when one was asked for.
    Here(Option<String>),
    /// Another computer's, over SSH.
    Elsewhere,
}

/// The pane in focus. Only its folder and whether an agent runs in it are kept.
#[derive(Debug, PartialEq)]
pub struct Pane {
    pub cwd: Option<PathBuf>,
    pub agent: bool,
}

/// What a `herdr` command line opens, `None` for the commands that show no panes (`server`, `pane list`, `update`).
/// `src/main.rs` and `src/session.rs` `configure_from_args`.
pub fn launch(args: &[String]) -> Option<Launch> {
    let mut rest = args.iter().skip(1).map(String::as_str);
    let (mut session, mut remote, mut words) = (None, false, Vec::new());
    while let Some(arg) = rest.next() {
        match arg {
            "--session" => session = Some(rest.next()?),
            "--remote" => {
                rest.next()?;
                remote = true;
            }
            "--remote-keybindings" => {
                rest.next()?;
            }
            "--handoff" => {}
            a if a.starts_with("--session=") => session = a.strip_prefix("--session="),
            a if a.starts_with("--remote=") => remote = true,
            a if a.starts_with('-') => return None,
            a => words.push(a),
        }
    }
    match words.as_slice() {
        [] | ["client"] => {}
        ["session", "attach", name] => session = Some(name),
        _ => return None,
    }
    if remote {
        return Some(Launch::Elsewhere);
    }
    let name = match session {
        // The name becomes a folder, so only what herdr accepts as one.
        Some(s) if s == "." || s == ".." || s.is_empty() || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) => return None,
        s => s.map(str::to_string),
    };
    Some(Launch::Here(name))
}

fn config_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(dir).join("herdr"));
    }
    if cfg!(windows) {
        std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("herdr"))
    } else {
        std::env::var_os("HOME").map(|d| PathBuf::from(d).join(".config/herdr"))
    }
}

/// `session` is the one the window's command line names.
pub fn socket_path(session: Option<&str>) -> Option<PathBuf> {
    if session.is_none() {
        if let Some(path) = std::env::var_os("HERDR_SOCKET_PATH") {
            return Some(PathBuf::from(path));
        }
    }
    let named = session.map(str::to_string).or_else(|| std::env::var("HERDR_SESSION").ok());
    let dir = config_dir()?;
    Some(match named.filter(|n| n != "default") {
        Some(name) => dir.join("sessions").join(name),
        None => dir,
    }
    .join("herdr.sock"))
}

#[cfg(unix)]
fn connect(socket: &Path) -> io::Result<std::os::unix::net::UnixStream> {
    let stream = std::os::unix::net::UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    Ok(stream)
}

#[cfg(windows)]
fn connect(socket: &Path) -> io::Result<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;

    // Lets whoever serves the pipe see who is asking, never act as them.
    const SECURITY_IDENTIFICATION: u32 = 0x0001_0000;
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(format!(r"\\.\pipe\{}", socket.to_string_lossy()))
}

fn ask(socket: &Path) -> io::Result<Vec<u8>> {
    let mut stream = connect(socket)?;
    stream.write_all(REQUEST.as_bytes())?;
    let mut reply = Vec::new();
    let mut chunk = [0u8; 4096];
    let mut bounded = stream.take(MAX_REPLY);
    while !reply.contains(&b'\n') {
        match bounded.read(&mut chunk)? {
            0 => break,
            n => reply.extend_from_slice(&chunk[..n]),
        }
    }
    Ok(reply)
}

// A folder on this computer. A share is refused: looking at one would send this computer's login to it.
fn local_folder(text: &str) -> Option<PathBuf> {
    let path = PathBuf::from(text);
    let shared = cfg!(windows) && (text.starts_with('\\') || text.starts_with('/'));
    (!shared && path.is_absolute()).then_some(path)
}

fn parse(reply: &[u8]) -> Option<Pane> {
    let line = reply.split_inclusive(|&b| b == b'\n').next().filter(|l| l.ends_with(b"\n"))?;
    let v: Value = serde_json::from_slice(line).ok()?;
    let result = v.get("result").filter(|r| v["id"] == "parallax" && r["type"] == "pane_current")?;
    let pane = result.get("pane").filter(|p| p.is_object())?;
    // The folder of the program in front in the pane, else the pane's own.
    let cwd = ["foreground_cwd", "cwd"].iter().find_map(|k| pane[*k].as_str()).and_then(local_folder);
    Some(Pane { cwd, agent: pane["agent"].as_str().is_some_and(|a| !a.is_empty()) })
}

/// The focused pane of the server at `socket`, `None` without one, on anything unexpected or after `TIMEOUT`.
pub fn current_pane(socket: &Path) -> Option<Pane> {
    // A pipe read has no time limit of its own, so it waits on a thread that can be left behind, a few at most.
    static WAITING: AtomicUsize = AtomicUsize::new(0);
    if WAITING.fetch_add(1, Ordering::SeqCst) >= MAX_WAITING {
        WAITING.fetch_sub(1, Ordering::SeqCst);
        return None;
    }
    let (tx, rx) = mpsc::channel();
    let socket = socket.to_path_buf();
    thread::spawn(move || {
        let _ = tx.send(ask(&socket));
        WAITING.fetch_sub(1, Ordering::SeqCst);
    });
    parse(&rx.recv_timeout(TIMEOUT).ok()?.ok()?)
}

/// A server speaking the protocol above, for one request.
#[cfg(test)]
pub mod fake {
    use std::io::{BufRead, BufReader, Write};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::Duration;

    fn socket() -> PathBuf {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        std::env::temp_dir().join(format!("parallax-herdr-{}-{}.sock", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)))
    }

    fn answer<S: std::io::Read + Write>(stream: S, reply: String, wait: Duration) {
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert_eq!(line, super::REQUEST);
        thread::sleep(wait);
        let _ = reader.get_mut().write_all(reply.as_bytes());
        // Held open, so the reply is read before the pipe goes.
        thread::sleep(Duration::from_millis(500));
    }

    #[cfg(unix)]
    pub fn serve(reply: String, wait: Duration) -> PathBuf {
        let path = socket();
        let _ = std::fs::remove_file(&path);
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        thread::spawn(move || answer(listener.accept().unwrap().0, reply, wait));
        path
    }

    #[cfg(windows)]
    pub fn serve(reply: String, wait: Duration) -> PathBuf {
        use std::os::windows::io::FromRawHandle;
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
        use windows_sys::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PIPE_TYPE_BYTE, PIPE_WAIT};

        let path = socket();
        let name: Vec<u16> = format!(r"\\.\pipe\{}", path.to_string_lossy()).encode_utf16().chain([0]).collect();
        // SAFETY: the name ends in a zero and outlives the call.
        let pipe = unsafe { CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE | PIPE_WAIT, 1, 65536, 65536, 0, std::ptr::null()) };
        assert_ne!(pipe, INVALID_HANDLE_VALUE);
        // SAFETY: just made, and owned by the file from here on.
        let pipe = unsafe { std::fs::File::from_raw_handle(pipe) };
        thread::spawn(move || {
            use std::os::windows::io::AsRawHandle;
            // SAFETY: the pipe is open. A client that already connected is fine too.
            unsafe { ConnectNamedPipe(pipe.as_raw_handle(), std::ptr::null_mut()) };
            answer(pipe, reply, wait);
        });
        path
    }

    /// The reply herdr sends, as `PaneInfo` serialises.
    pub fn pane(cwd: &std::path::Path, agent: Option<&str>) -> String {
        let mut pane = serde_json::json!({
            "pane_id": "w1:p1", "terminal_id": "t1", "workspace_id": "w1", "tab_id": "w1:t1", "focused": true,
            "cwd": cwd.to_string_lossy(), "agent_status": "idle", "revision": 0,
        });
        if let Some(agent) = agent {
            pane["agent"] = agent.into();
        }
        format!("{}\n", serde_json::json!({ "id": "parallax", "result": { "type": "pane_current", "pane": pane } }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Option<Launch> {
        launch(&line.split(' ').map(str::to_string).collect::<Vec<_>>())
    }

    #[test]
    fn only_commands_that_show_panes_are_looked_up() {
        assert_eq!(args("herdr"), Some(Launch::Here(None)));
        assert_eq!(args("herdr client"), Some(Launch::Here(None)));
        for named in ["herdr --session work", "herdr --session=work", "herdr session attach work"] {
            assert_eq!(args(named), Some(Launch::Here(Some("work".into()))), "{named}");
        }
        assert_eq!(args("herdr --remote me@box"), Some(Launch::Elsewhere));
        assert_eq!(args("herdr --remote=box --session work"), Some(Launch::Elsewhere));
        for other in ["herdr server", "herdr pane list", "herdr update", "herdr --version", "herdr --machine box pane list", "herdr --session ../x"] {
            assert_eq!(args(other), None, "{other}");
        }
    }

    #[test]
    fn the_focused_pane_is_asked_of_the_server() {
        let dir = std::env::temp_dir();
        let socket = fake::serve(fake::pane(&dir, Some("claude")), Duration::ZERO);
        assert_eq!(current_pane(&socket), Some(Pane { cwd: Some(dir.clone()), agent: true }));
        let socket = fake::serve(fake::pane(&dir, None), Duration::ZERO);
        assert_eq!(current_pane(&socket), Some(Pane { cwd: Some(dir), agent: false }));
    }

    #[test]
    fn a_slow_wrong_or_missing_server_gives_nothing() {
        assert_eq!(current_pane(Path::new("/no/such/herdr.sock")), None);
        let slow = fake::serve(fake::pane(&std::env::temp_dir(), None), Duration::from_secs(2));
        let started = std::time::Instant::now();
        assert_eq!(current_pane(&slow), None);
        assert!(started.elapsed() < Duration::from_secs(1));
        let error = "{\"id\":\"parallax\",\"error\":{\"code\":\"pane_not_found\",\"message\":\"pane not found\"}}\n";
        for reply in [error.to_string(), "nonsense\n".into(), "x".repeat(2 * MAX_REPLY as usize)] {
            assert_eq!(current_pane(&fake::serve(reply, Duration::ZERO)), None);
        }
    }

    #[test]
    fn a_share_is_not_a_folder() {
        for bad in [r"\\host\share\x", "//host/share/x", "relative", ""] {
            assert!(local_folder(bad).is_none() || !cfg!(windows), "{bad}");
        }
    }
}

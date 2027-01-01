#![cfg_attr(windows, windows_subsystem = "windows")]

mod api;
mod api_proof;
mod browser;
mod classify;
mod diag;
mod dirwatch;
mod environment;
mod evidence;
mod exclusions;
mod focus;
mod git;
mod herdr;
mod http;
#[cfg(unix)]
mod ingest;
mod instance;
mod log;
mod logs;
mod platform;
mod ports;
#[cfg(test)]
mod proof_e2e;
mod project_ids;
mod recorder;
mod reading_pref;
mod relay;
mod screen;
mod sessions;
mod shadow;
mod status;
mod tokens;
mod tray;
mod tracking;
mod update;
mod upload;
mod wakatime;
mod watch;
mod window_kind;
mod programs;

use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use parallax_core::account;
use parallax_core::event::{Category, Event};
use parallax_core::paths;

use crate::browser::BrowserState;
use crate::diag::diag;
use crate::exclusions::Excluded;
use crate::platform::{Backends, Sinks};
use crate::recorder::Recorder;
use crate::sessions::Sessions;
use crate::shadow::Shadow;

pub enum Msg {
    Event(Event),
    Hook(Event),
    /// Events read from agent logs. Answered with how many of them, from the start, are dealt with (written, or left
    /// out on purpose) and whether the log is on disk, so the log cursors only move past what was kept.
    Logs(Vec<Event>, mpsc::SyncSender<(usize, bool)>),
    PresenceReady,
    /// Sent right after `PresenceReady` by backends that report `Input`, so a recorder never writes made-up input bits for one that doesn't.
    InputReady,
    /// The unix second of an input, sent at most about once a second.
    Input(f64),
    PresenceLost,
    Resumed,
    Idled,
    /// The screen was unlocked and the computer awake at every look from `from` to `to` (`platform::watch_awake`).
    Awake { from: f64, to: f64 },
    Pause(f64),
    Resume,
    SetTracking(bool, Option<mpsc::SyncSender<bool>>),
    /// What the window in front is for, sent after its focus and whenever it changes. Not an event: the recorder writes
    /// `window_kind` from it.
    Window(Option<Category>),
    SetWindowKinds(bool, mpsc::SyncSender<bool>),
    /// The program in front, for the kept list (`programs`). Never written to the event log.
    Program(Option<programs::Front>),
    Quit,
    Backends(Backends),
}

#[cfg(test)]
fn fixture_command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    let mut cmd = std::process::Command::new(program);
    cmd.stdin(std::process::Stdio::null());
    // This test binary normally has the GUI subsystem; a console program otherwise creates a window.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    cmd
}

pub fn now() -> f64 {
    let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    (d.as_secs_f64() * 1000.0).round() / 1000.0
}

fn run(replace: Option<u32>, local_only: bool, keep_alive: bool) -> Result<()> {
    let dir = paths::ensure_data_dir().map_err(|e| {
        eprintln!("parallaxd: refusing to start: {e:#}");
        e
    })?;
    let quit = paths::quit_marker(&dir);
    // The restart task looks every few minutes: leave no trace when there is nothing to do.
    if keep_alive && (quit.exists() || instance::acquire(&dir)?.is_none()) {
        return Ok(());
    }
    parallax_core::account::remove_stale_tmp(&dir);
    diag::init(&dir);
    let wait = match replace {
        Some(pid) => {
            diag!("parallaxd: taking over from {pid}");
            Duration::from_secs(30)
        }
        None => Duration::from_secs(2),
    };
    let Some(_instance) = instance::acquire_within(&dir, wait)? else {
        diag!("parallaxd: already running, exiting");
        return Ok(());
    };
    let _ = std::fs::remove_file(&quit);
    // Started from a terminal, parallaxd would keep that terminal's folder (often a project) as its own, and Windows
    // won't delete or rename a folder a running process is in. The updater passes it on, so it lasted until a reboot.
    if dir.is_absolute() {
        let _ = std::env::set_current_dir(&dir);
    }
    let status = status::shared();
    let tracking = Arc::new(tracking::Tracking::open(dir.clone()));
    if let Some(e) = tracking.load_error() {
        diag!("parallaxd: tracking disabled because the local tracking setting could not be read: {e}");
    }
    status::set(&status, |s| {
        s.tracking_off = !tracking.active();
        s.tracking_error = tracking.load_error().is_some();
    });
    if !local_only {
        update::begin(&dir);
        match account::load_checked(&dir) {
            Ok(Some(acct)) => {
                status::set(&status, |s| {
                    s.username = Some(acct.username);
                    s.server = Some(acct.server);
                });
            }
            Ok(None) => {}
            Err(e) => {
                diag!("parallaxd: account unreadable: {e:#}");
            }
        }
    }
    let browser = Arc::new(BrowserState::default());
    let excluded = Arc::new(Excluded::new(dir.clone()));
    let (tx, rx) = mpsc::channel::<Msg>();
    #[cfg(unix)]
    if !local_only {
        ingest::listen(paths::socket_path(), tx.clone())?;
        // Events spooled while parallaxd was down stay in their file until the excluded folders can be read.
        let (excluded, tx) = (excluded.clone(), tx.clone());
        thread::spawn(move || {
            while !excluded.known() {
                thread::sleep(Duration::from_secs(5));
            }
            ingest::drain_spool(&paths::spool_path(), &tx);
        });
    }
    let hooks = !local_only && std::env::var_os("PARALLAX_HOOKS").is_some();

    let window_kinds = Arc::new(window_kind::Setting::open(&dir));
    let kept = programs::Kept::open(&dir);
    let recorder = Recorder::open(&dir, status.clone(), hooks, tracking.clone())?.hold_for(excluded.clone()).note_windows(window_kinds.clone()).keep_programs(kept.clone());
    let (wtx, wrx) = mpsc::channel();
    let (gtx, grx) = mpsc::channel();
    git::spawn(grx, gtx.clone(), tx.clone(), dir.clone(), excluded.clone(), tracking.clone());
    watch::spawn(wrx, wtx.clone(), tx.clone(), dir.clone(), gtx, excluded.clone(), tracking.clone());
    let sessions = Arc::new(Sessions::load(dir.join("sessions.json")));
    let shadow = Arc::new(Shadow::new()?);
    let bound = Arc::new(AtomicBool::new(false));
    let relay = (!local_only).then(|| {
        logs::spawn(tx.clone(), wtx.clone(), dir.join("sources.json"), excluded.clone(), sessions.clone(), shadow.clone(), tracking.clone());
        // Signed events recorded before Off remain eligible to sync; collection gates are separate.
        let (request_update, update_requests) = update::request_channel();
        upload::spawn(dir.clone(), status.clone(), request_update);
        tokens::spawn(dir.clone(), excluded.clone(), tracking.clone());
        update::spawn(dir.clone(), status.clone(), update_requests);
        wakatime::keep(dir.clone(), bound.clone());
        shadow::spawn(shadow.clone(), dir.clone(), bound.clone(), tx.clone(), tracking.clone());
        Arc::new(relay::spawn(dir.clone()))
    });
    let reading = Arc::new(reading_pref::ReadingPref::default());
    if !local_only { reading_pref::ReadingPref::spawn(dir.clone(), reading.clone(), status.clone()); }
    let (ftx, frx) = mpsc::channel();
    focus::spawn(frx, tx.clone(), wtx, browser.clone(), excluded.clone(), tracking.clone(), reading, window_kinds);
    let backends = platform::spawn(Sinks { foreground: ftx, events: tx.clone() });
    platform::watch_awake(tx.clone());
    let waka = api::Wakatime { shadow, sessions, bound: bound.clone() };
    let data = dir.clone();
    api::spawn(api::Ctx::new(paths::API_PORT, dir.clone(), status.clone(), browser, excluded, tx.clone(), relay, waka).with_programs(kept), paths::API_PORT);
    diag!("parallaxd: started, log dir {}", dir.display());

    thread::Builder::new().name("recorder".into()).spawn(move || {
        let code = match recorder.run(backends, rx) {
            Ok(()) => {
                let _ = std::fs::write(paths::quit_marker(&data), "");
                0
            }
            Err(e) => {
                diag!("parallaxd: {e:#}");
                1
            }
        };
        if !local_only {
            wakatime::give_back(&data, &bound);
        }
        std::process::exit(code)
    })?;
    // The tray owns the main thread (macOS and Windows need it there) and is not needed for
    // tracking: if it can't start, the recorder carries on and this thread just waits.
    if let Err(e) = tray::run(status, tx, dir) {
        diag!("parallaxd: running without a tray: {e:#}");
    }
    loop {
        thread::park();
    }
}

fn replaces() -> Option<u32> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == "--replace").and_then(|i| args.get(i + 1)?.parse().ok())
}

fn main() -> ExitCode {
    if matches!(std::env::args().nth(1).as_deref(), Some("-h" | "--help")) {
        println!("usage: parallaxd [--local]\n       parallaxd --version");
        return ExitCode::SUCCESS;
    }
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("parallaxd {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if std::env::args().nth(1).as_deref() == Some("--watch-update") {
        update::watch();
        return ExitCode::SUCCESS;
    }
    let local_only = std::env::args().any(|arg| arg == "--local");
    let keep_alive = std::env::args().any(|arg| arg == "--keep-alive");
    match run(replaces(), local_only, keep_alive) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            diag!("parallaxd: {e:#}");
            ExitCode::from(1)
        }
    }
}

//! The replay buffer: while it is on, the last minutes of one screen or window the user picked stay on this computer,
//! and older ones are deleted unless they are kept.
//!
//! It turns on only from `recording_start`, never by itself. It reads the tracker's log to see project work and writes
//! nothing to it. While it is on, a small window that stays on top says so. Pictures leave this computer only when the
//! user answers a proof request (`proof.rs`), which goes through the tracker.
//! `replay.rs` has the rules, `kept.rs` what stays, `edit.rs` cuts and covered areas, `footage.rs` the files,
//! `old.rs` those of earlier versions, `seal.rs` their encryption, `identity.rs` the names for where they are from,
//! `proof.rs` what is sent for a proof request, `signals.rs` the tracker's log, `private.rs` what is never captured,
//! `windows.rs`, `linux.rs` and `macos.rs` the pictures, `encode.rs` their files and `grabber.rs` the thread they are
//! taken on.

mod edit;
mod edit_commands;
mod edit_picture;
mod edit_review;
mod encode;
mod footage;
mod grabber;
mod identity;
mod kept;
mod names;
mod old;
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
mod platform;
mod private;
mod proof;
mod timelapse;
mod replay;
mod seal;
mod settings;
mod signals;
pub(crate) mod snapshot;
mod writer;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{mpsc, Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::GlobalShortcutExt as _;

use crate::bridge;
pub use edit_commands::*;
pub use proof::*;
pub use timelapse::*;
pub(crate) use proof::asked;
use footage::{End, Miss, Surface, SurfaceKind, Why, FRAME_INTERVAL_MS};
use grabber::Grabber;
use identity::Identity;
use kept::{Expiring, Playback, Recording};
use platform::Target;
use replay::{Active, Grab, Recorder, LIMIT_BYTES};
use settings::Settings;
use signals::Reader;
use writer::{Disk, Job};

pub(crate) const INDICATOR_LABEL: &str = "indicator";
pub(crate) const STATUS_EVENT: &str = "recording://status";
const INDICATOR_MARGIN: i32 = 16;
const INDICATOR_WAIT: Duration = Duration::from_secs(10);
/// How often the tracker's log is looked at and old footage deleted, while there is any.
const HOUSE_EVERY: Duration = Duration::from_secs(2);
/// With nothing in the buffer only kept things reaching their date are left to do.
const HOUSE_IDLE: Duration = Duration::from_secs(3600);
/// How often to look whether something else is on the screen, which asks for a picture before the next one is due.
const CONTEXT_EVERY: Duration = Duration::from_secs(1);
/// How long saving and turning off wait for a picture of this very moment before they go without.
const LAST_PICTURE_WAIT: Duration = Duration::from_millis(2500);
/// How long one picture is waited for. One that takes longer is dropped and its time is a gap.
const GRAB_LIMIT: Duration = Duration::from_secs(5);
/// How long the status waits for the picture just taken, so that it counts it. A busy disk is not waited for.
const PUBLISH_WAIT: Duration = Duration::from_millis(250);
/// How long the end of the app waits for what is still to be written and deleted.
const QUIT_WAIT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Serialize)]
pub struct Source {
    id: String,
    kind: SurfaceKind,
    name: String,
    app: Option<String>,
    width: u32,
    height: u32,
    primary: bool,
    minimized: bool,
    /// The user excluded this app, or it is a private browser window, so it cannot be picked.
    excluded: bool,
}

/// How the last request to save went. The shortcut has no other way to answer.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Saved {
    /// Grows with every request.
    count: u64,
    captured_ms: u64,
    problem: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Status {
    /// Grows with every status, so an answer that arrives late can be told from a newer one.
    rev: u64,
    supported: bool,
    /// `windows`, `linux` or `macos`, for the words that differ between them.
    #[serde(default)]
    system: String,
    /// Why nothing can be recorded on this system, when `supported` is false.
    #[serde(default)]
    unavailable: Option<String>,
    /// Why whole screens cannot be recorded here, although windows can.
    #[serde(default)]
    screens_off: Option<String>,
    /// Why what is on the disk cannot be opened right now, so that it is not listed.
    #[serde(default)]
    sealed_away: Option<String>,
    active: Option<Active>,
    /// Why capture ended without the user asking for it, until they dismiss it.
    ended: Option<End>,
    /// Captured time that could be saved right now.
    buffered_ms: u64,
    saved: Option<Saved>,
    /// Changes whenever the list of kept things does.
    kept_rev: u64,
    used_bytes: u64,
    limit_bytes: u64,
    interval_ms: u64,
    folder: String,
    settings: Settings,
    /// Kept sessions that are deleted within a day.
    #[serde(default)]
    expiring: Option<Expiring>,
    /// Why the shortcut does not work.
    shortcut_problem: Option<String>,
}

/// What the tray shows about capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Light {
    Off,
    On,
    /// On, and what is captured now stays.
    Keeping,
    /// On, but there is nothing to take a picture of right now.
    Waiting,
    Paused,
    /// It ended without being asked to, and the user has not dismissed that yet.
    Ended,
}

impl Status {
    pub(crate) fn light(&self) -> Light {
        match &self.active {
            Some(active) if active.paused => Light::Paused,
            Some(active) if active.missing.is_some() => Light::Waiting,
            Some(active) if !active.keeping.is_empty() => Light::Keeping,
            Some(_) => Light::On,
            None if self.ended.is_some() => Light::Ended,
            None => Light::Off,
        }
    }

    pub(crate) fn can_save(&self) -> bool {
        self.buffered_ms > 0
    }

    /// How many kept sessions are deleted within a day.
    pub(crate) fn expiring(&self) -> u32 {
        self.expiring.as_ref().map_or(0, |soon| soon.count)
    }
}

struct Inner {
    recorder: Recorder,
    /// Whether what is on the disk was read back. That takes the key, and reading without it would delete what it
    /// cannot open.
    loaded: bool,
    sealed_away: Option<String>,
    settings: Settings,
    saved: Option<Saved>,
    rev: u64,
}

#[derive(Default)]
struct Shortcut {
    registered: Option<String>,
    problem: Option<String>,
}

pub struct Shared {
    inner: Mutex<Inner>,
    changed: Condvar,
    /// The last status that was sent. Held while sending, so windows and tray see them in order. Never taken on the
    /// main thread, because sending waits for it. The same goes for `shortcut`.
    sent: Mutex<u64>,
    shortcut: Mutex<Shortcut>,
    /// The writer of the recorder, to wait for it without holding the recorder.
    disk: Arc<Disk>,
    /// Takes the pictures of every run, so that there is never more than one that is held up.
    grabber: Grabber,
}

fn wall_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    fn wait<'a>(&self, guard: MutexGuard<'a, Inner>, time: Duration) -> MutexGuard<'a, Inner> {
        let waited = self.changed.wait_timeout(guard, time);
        waited.unwrap_or_else(PoisonError::into_inner).0
    }

    /// Reads back what is on the disk, once, and as soon as it can be opened. With `make` the user asked for
    /// recording just now.
    fn load(&self, make: bool) -> Result<(), String> {
        {
            let inner = lock(&self.inner);
            // With nothing on the disk the key store is left alone until the user asks for recording.
            if inner.loaded || !(make || inner.recorder.has_footage()) {
                return Ok(());
            }
        }
        // Not while the recorder is held: the key store may ask the user for a password.
        let ready = seal::ready(make);
        let mut inner = lock(&self.inner);
        inner.sealed_away = ready.clone().err();
        if ready.is_ok() && !inner.loaded {
            inner.recorder.load(platform::clock(), wall_ms());
            inner.loaded = true;
        }
        ready
    }

    fn status(&self) -> Status {
        let (unavailable, screens_off) = platform::limits();
        let shortcut_problem = lock(&self.shortcut).problem.clone();
        let now = platform::clock();
        let mut inner = lock(&self.inner);
        inner.rev += 1;
        let recorder = &inner.recorder;
        let sealed_away = inner.sealed_away.clone();
        Status {
            rev: inner.rev,
            supported: unavailable.is_none(),
            system: platform::SYSTEM.to_string(),
            unavailable,
            screens_off,
            // With nothing on the disk there is nothing to say.
            sealed_away: sealed_away.filter(|_| recorder.has_footage()),
            active: recorder.active(now),
            ended: recorder.ended(),
            buffered_ms: recorder.buffered_ms(now),
            saved: inner.saved.clone(),
            kept_rev: recorder.kept_rev(),
            used_bytes: recorder.used(),
            limit_bytes: recorder.limit(),
            interval_ms: FRAME_INTERVAL_MS,
            folder: recorder.root().to_string_lossy().into_owned(),
            settings: inner.settings.clone(),
            expiring: recorder.expiring(now, wall_ms()),
            shortcut_problem,
        }
    }

    /// Applies a change. That wakes the house, which forces its log lines to the disk at once.
    fn update<T>(&self, change: impl FnOnce(&mut Inner) -> T) -> T {
        let result = change(&mut lock(&self.inner));
        self.changed.notify_all();
        result
    }

    /// Tries again what failed and forces what was written to the disk. That can take seconds on a slow disk, so
    /// only the house does it, without holding the recorder. If the disk refuses to write or keep what capture
    /// produces, capture ends, and true says so.
    fn flush(&self) -> bool {
        self.disk.retry();
        let synced = self.disk.sync();
        let now = platform::clock();
        let mut inner = lock(&self.inner);
        let was_on = inner.recorder.run_id().is_some();
        inner.recorder.settle(now);
        if !synced {
            inner.recorder.stop(End::WriteFailed, now);
        }
        let ended = was_on && inner.recorder.run_id().is_none();
        drop(inner);
        if ended {
            self.changed.notify_all();
        }
        ended
    }
}

pub fn init(app: &AppHandle) -> tauri::Result<()> {
    let root = app.path().app_local_data_dir()?.join("recordings");
    let settings = Settings::load(&root);
    let recorder = Recorder::new(root, seal::OS, LIMIT_BYTES, settings.buffer_ms());
    let disk = recorder.disk();
    let writer = disk.clone();
    std::thread::Builder::new()
        .name("recorder-writer".to_string())
        .spawn(move || writer.serve())?;
    app.manage(Shared {
        inner: Mutex::new(Inner {
            recorder,
            loaded: false,
            sealed_away: None,
            settings,
            saved: None,
            rev: 0,
        }),
        changed: Condvar::new(),
        sent: Mutex::new(0),
        shortcut: Mutex::default(),
        disk,
        grabber: Grabber::default(),
    });
    app.manage(proof::Proof::default());
    // Opening what is there can take seconds, which would hold up the window. Whoever asks for it meanwhile waits.
    let (locked, wait) = mpsc::channel();
    let house = app.clone();
    std::thread::Builder::new()
        .name("recorder-house".to_string())
        .spawn(move || {
            let shared = house.state::<Shared>();
            // Windows opens everything at once, while whoever asks meanwhile waits. Elsewhere the key store is asked
            // first, without keeping anyone waiting.
            #[cfg(windows)]
            {
                let mut inner = lock(&shared.inner);
                let _ = locked.send(());
                inner.recorder.load(platform::clock(), wall_ms());
                inner.loaded = true;
                drop(inner);
                // A recording may have expired, with a time-lapse of it left behind.
                timelapse::sweep(&house);
            }
            #[cfg(not(windows))]
            {
                let _ = locked.send(());
                // Also where nothing can be recorded now: what was recorded can still be watched, and still expires.
                let _ = shared.load(false);
            }
            publish(&house);
            keep_house(&house);
        })?;
    let _ = wait.recv();
    Ok(())
}

/// Ends capture while the app closes. Nobody would be there to delete the buffer once it is too old, so it goes now.
/// Waits a few seconds for the disk at most; what that leaves is seen to at the next start. Runs on the main thread,
/// so it tells nobody.
pub fn shutdown(app: &AppHandle) {
    if let Some(shared) = app.try_state::<Shared>() {
        shared.update(|inner| {
            inner.recorder.stop(End::AppQuit, platform::clock());
            inner.recorder.discard();
        });
        shared.disk.retry();
        shared.disk.finish(QUIT_WAIT);
    }
}

/// Applies a change and tells the windows and the tray. Must not be called on the main thread.
fn change<T>(app: &AppHandle, apply: impl FnOnce(&mut Inner) -> T) -> (T, Status) {
    let result = app.state::<Shared>().update(apply);
    (result, publish(app))
}

/// Like `change`, and then waits, without holding the recorder, until what it queued is written and deleted. False
/// says that not all of it could be; the writer goes on trying.
fn change_written<T>(app: &AppHandle, apply: impl FnOnce(&mut Inner) -> T) -> (T, Status, bool) {
    let shared = app.state::<Shared>();
    let disk = &shared.disk;
    let (result, from, to) = shared.update(|inner| {
        let from = disk.mark();
        let result = apply(inner);
        (result, from, disk.mark())
    });
    let written = disk.wait(from, to);
    (result, publish(app), written)
}

/// Whether capture is on, or pictures that nobody saved are still held. Both are lost when the app ends.
pub(crate) fn holds_pictures(app: &AppHandle) -> bool {
    app.try_state::<Shared>().is_some_and(|shared| {
        let status = shared.status();
        status.active.is_some() || status.buffered_ms > 0
    })
}

pub(crate) fn pause(app: &AppHandle) -> Status {
    change(app, |inner| inner.recorder.pause(platform::clock())).1
}

pub(crate) fn resume(app: &AppHandle) -> Status {
    change(app, |inner| inner.recorder.resume(platform::clock())).1
}

/// Takes one last picture, so that the end is on the footage too, and turns capture off. While paused there is none,
/// so pausing first is the way to end without a picture.
pub(crate) fn stop(app: &AppHandle) -> Status {
    picture_of_now(app, Why::End);
    turn_off(app)
}

fn turn_off(app: &AppHandle) -> Status {
    change(app, |inner| {
        inner.recorder.stop(End::User, platform::clock())
    })
    .1
}

/// Waits for a picture of this moment, but not for long.
fn picture_of_now(app: &AppHandle, why: Why) {
    let shared = app.state::<Shared>();
    let asked = platform::clock();
    let mut inner = lock(&shared.inner);
    if inner.recorder.hurry(asked, why) {
        shared.changed.notify_all();
        let waiting = |inner: &mut Inner| !inner.recorder.is_settled(asked);
        let waited = shared
            .changed
            .wait_timeout_while(inner, LAST_PICTURE_WAIT, waiting);
        drop(waited.unwrap_or_else(PoisonError::into_inner));
    }
}

/// Cuts the last minutes out of the buffer, up to this moment: a picture of now is taken first.
pub(crate) fn save(app: &AppHandle) -> Status {
    picture_of_now(app, Why::Save);
    // The clip is decided at once, so that it ends here however long the disk takes.
    let (clips, _, written) = change_written(app, |inner| {
        inner.recorder.settle(platform::clock());
        let within_ms = u64::from(inner.settings.save_min) * 60_000;
        inner.recorder.save(within_ms, platform::clock(), wall_ms())
    });
    change(app, |inner| {
        // Only now is it known how much of the clip is on the disk.
        inner.recorder.settle(platform::clock());
        let result = clips.and_then(|clips| match written {
            true => Ok(inner.recorder.captured_in(&clips, platform::clock())),
            false => Err("Could not write the clip to the disk. It is tried again.".to_string()),
        });
        inner.saved = Some(Saved {
            count: inner.saved.as_ref().map_or(0, |saved| saved.count) + 1,
            captured_ms: *result.as_ref().unwrap_or(&0),
            problem: result.err(),
        });
    })
    .1
}

fn publish(app: &AppHandle) -> Status {
    let shared = app.state::<Shared>();
    set_shortcut(app, &shared);
    let status = shared.status();
    let mut sent = lock(&shared.sent);
    if status.rev > *sent {
        *sent = status.rev;
        let _ = app.emit(STATUS_EVENT, &status);
        if status.light() == Light::Off {
            if let Some(window) = app.get_webview_window(INDICATOR_LABEL) {
                let _ = window.hide();
            }
        }
    }
    status
}

/// The project of the newest sign of work in the tracker's log, since `since_ms`.
pub(crate) fn last_project(since_ms: i64) -> Option<String> {
    let signals = Reader::new(bridge::data_dir()).poll(since_ms);
    signals.into_iter().max_by_key(|s| s.at_ms).map(|s| s.project)
}

/// The shortcut belongs to Parallax only while capture is on. Other programs can use it the rest of the time.
fn set_shortcut(app: &AppHandle, shared: &Shared) {
    let mut shortcut = lock(&shared.shortcut);
    let wanted = {
        let inner = lock(&shared.inner);
        let is_on = inner.recorder.run_id().is_some();
        inner.settings.shortcut.clone().filter(|_| is_on)
    };
    if shortcut.registered == wanted {
        return;
    }
    if let Some(keys) = shortcut.registered.take() {
        let _ = app.global_shortcut().unregister(keys.as_str());
    }
    shortcut.problem = None;
    if let Some(keys) = &wanted {
        if app.global_shortcut().register(keys.as_str()).is_err() {
            shortcut.problem = Some(format!(
                "{keys} does not work, because another program uses it."
            ));
        }
    }
    // Also when it failed, so that it is not tried again with every picture.
    shortcut.registered = wanted;
}

/// Takes the pictures for one run, and ends with it.
fn run(app: &AppHandle, id: &str, target: &Target) {
    let shared = app.state::<Shared>();
    // What was on the screen the last time. Nothing while paused: then nobody looks.
    let mut before = None;
    loop {
        let inner = lock(&shared.inner);
        let wait = match inner.recorder.next_frame(id, platform::clock()) {
            None => return,
            Some(Some(0)) => None,
            Some(Some(ms)) => Some(CONTEXT_EVERY.min(Duration::from_millis(ms))),
            Some(None) => {
                before = None;
                drop(shared.wait(inner, HOUSE_IDLE));
                continue;
            }
        };
        if let Some(wait) = wait {
            drop(shared.wait(inner, wait));
            let context = platform::context(target);
            if before.replace(context).is_some_and(|old| old != context) {
                let mut inner = lock(&shared.inner);
                inner.recorder.context_changed(platform::clock());
            }
            continue;
        }
        drop(inner);
        // Read before the picture, so that a change while it is taken asks for another one.
        before = Some(platform::context(target));
        let mut inner = lock(&shared.inner);
        let tick = inner.recorder.begin_tick(platform::clock(), wall_ms());
        let excluded = inner.settings.exclude_apps.clone();
        drop(inner);
        if let Some(tick) = tick {
            // The lock is free meanwhile, so a pause never waits for a picture or for the disk.
            let of = target.clone();
            let picture = shared.grabber.take(GRAB_LIMIT, move || {
                catch_unwind(AssertUnwindSafe(|| platform::grab(&of, &excluded)))
                    .unwrap_or(Grab::Miss(Miss::Failed))
            });
            // Nothing came in time. A window that closed meanwhile still ends capture.
            let picture = picture.unwrap_or_else(|| match platform::is_gone(target) {
                true => Grab::Gone,
                false => Grab::Miss(Miss::Stalled),
            });
            let picture = tick.in_time(picture);
            let saved = tick.save(&picture);
            // Nothing here waits for the disk, which can take seconds and would make the next picture late. After a
            // pause or stop the picture does not reach it at all.
            shared.update(|inner| inner.recorder.end_tick(tick, picture, saved));
            shared.disk.catch_up(PUBLISH_WAIT);
        }
        publish(app);
    }
}

/// Looks for signs of project work and deletes what is too old, for as long as the app runs.
fn keep_house(app: &AppHandle) {
    let shared = app.state::<Shared>();
    let mut reader = None;
    let mut keeping = Vec::new();
    let mut expiring = None;
    loop {
        let inner = lock(&shared.inner);
        let wanted = !inner.recorder.is_idle() && inner.settings.keep_sessions;
        let since = wall_ms() - inner.settings.buffer_ms() as i64;
        drop(inner);
        let signals = if wanted {
            let reader = reader.get_or_insert_with(|| Reader::new(bridge::data_dir()));
            reader.poll(since)
        } else {
            reader = None;
            Vec::new()
        };

        let mut inner = lock(&shared.inner);
        let (now, wall) = (platform::clock(), wall_ms());
        let mut began = false;
        if inner.settings.keep_sessions {
            for signal in signals {
                began |= inner
                    .recorder
                    .work(&signal.project, signal.at_ms, now, wall);
            }
        }
        let expired = inner.recorder.expire(now, wall);
        let kept_now = inner.recorder.keeping(now);
        let soon = inner.recorder.expiring(now, wall);
        drop(inner);
        let failed = shared.flush();
        if began {
            shared.changed.notify_all();
        }
        if failed || expired || kept_now != keeping || soon != expiring {
            keeping = kept_now;
            expiring = soon;
            publish(app);
        }

        let inner = lock(&shared.inner);
        // What was written since the flush above would otherwise wait for the next hour.
        let is_idle = inner.recorder.is_idle() && !shared.disk.is_busy();
        drop(shared.wait(inner, if is_idle { HOUSE_IDLE } else { HOUSE_EVERY }));
    }
}

fn indicator(app: &AppHandle) -> Result<WebviewWindow, String> {
    if let Some(window) = app.get_webview_window(INDICATOR_LABEL) {
        return Ok(window);
    }
    let windows = &app.config().app.windows;
    let config = windows
        .iter()
        .find(|window| window.label == INDICATOR_LABEL)
        .ok_or_else(|| "The recording indicator is missing from the configuration".to_string())?;
    let (loaded, wait) = mpsc::channel();
    let window = WebviewWindowBuilder::from_config(app, config)
        .map(|builder| {
            builder.on_page_load(move |_, page| {
                if page.event() == PageLoadEvent::Finished {
                    let _ = loaded.send(());
                }
            })
        })
        .and_then(WebviewWindowBuilder::build)
        .map_err(|error| format!("Could not create the recording indicator: {error}"))?;
    // An empty window would not say that something is being recorded.
    if wait.recv_timeout(INDICATOR_WAIT).is_err() {
        let _ = window.destroy();
        return Err("The recording indicator did not load, so nothing was recorded.".to_string());
    }
    Ok(window)
}

fn show_indicator(window: &WebviewWindow) -> tauri::Result<()> {
    if let Some(monitor) = window.primary_monitor()? {
        let (area, size) = (monitor.work_area(), window.outer_size()?);
        window.set_position(PhysicalPosition::new(
            area.position.x + (area.size.width as i32 - size.width as i32 - INDICATOR_MARGIN),
            area.position.y + (area.size.height as i32 - size.height as i32 - INDICATOR_MARGIN),
        ))?;
    }
    window.show()?;
    platform::show_on_every_desktop(window);
    Ok(())
}

#[tauri::command(async)]
pub fn recording_status(shared: State<'_, Shared>) -> Status {
    shared.status()
}

#[tauri::command(async)]
pub fn recording_sources(shared: State<'_, Shared>) -> Result<Vec<Source>, String> {
    if let Some(why) = platform::limits().0 {
        return Err(why);
    }
    platform::permit()?;
    let excluded = lock(&shared.inner).settings.exclude_apps.clone();
    let sources = platform::sources(&excluded).into_iter();
    Ok(sources.map(|s| s.0).collect())
}

/// Turns capture on for one screen or window. The only way that happens.
#[tauri::command(async)]
pub fn recording_start(app: AppHandle, source: String) -> Result<Status, String> {
    if let Some(why) = platform::limits().0 {
        return Err(why);
    }
    // Before anything is taken: there has to be a key to seal it with.
    app.state::<Shared>().load(true)?;
    let excluded = lock(&app.state::<Shared>().inner)
        .settings
        .exclude_apps
        .clone();
    let (picked, target) = platform::sources(&excluded)
        .into_iter()
        .find(|(known, _)| known.id == source)
        .ok_or_else(|| "That screen or window is no longer there. Pick again.".to_string())?;
    if picked.excluded {
        return Err(format!(
            "{} is not captured, because it is excluded or a private window.",
            picked.app.unwrap_or(picked.name)
        ));
    }
    let surface = Surface {
        kind: picked.kind,
        name: picked.name,
        app: picked.app,
    };
    // No picture is taken before the indicator is on the screen. Showing it can take seconds, so capture begins after
    // that: otherwise its first seconds would have no picture.
    let window = indicator(&app)?;
    if let Err(error) = show_indicator(&window) {
        publish(&app);
        return Err(format!("Could not show the recording indicator: {error}"));
    }
    // Read before the recorder is held. If that fails, starting reports it.
    let root = lock(&app.state::<Shared>().inner)
        .recorder
        .root()
        .to_path_buf();
    let identity = Identity::load(&root, seal::OS);
    let (id, _) = change(&app, |inner| {
        if let Ok(identity) = identity {
            inner.recorder.set_identity(identity);
        }
        inner
            .recorder
            .start(surface, &source, platform::clock(), wall_ms())
            .map(|()| inner.recorder.run_id().unwrap_or_default())
    });
    let id = id?;
    // Something else may have hidden it meanwhile, because capture was still off.
    let running = window
        .show()
        .map_err(|error| format!("Could not show the recording indicator: {error}"))
        .and_then(|()| {
            platform::show_on_every_desktop(&window);
            let app = app.clone();
            std::thread::Builder::new()
                .name("recorder".to_string())
                .spawn(move || run(&app, &id, &target))
                .map_err(|error| format!("Could not start the recorder: {error}"))
        });
    if let Err(error) = running {
        turn_off(&app);
        return Err(error);
    }
    // Also hides the indicator again if capture was turned off while it was being shown.
    Ok(publish(&app))
}

#[tauri::command(async)]
pub fn recording_pause(app: AppHandle) -> Status {
    pause(&app)
}

#[tauri::command(async)]
pub fn recording_resume(app: AppHandle) -> Status {
    resume(&app)
}

#[tauri::command(async)]
pub fn recording_stop(app: AppHandle) -> Status {
    stop(&app)
}

/// The user has read why capture ended.
#[tauri::command(async)]
pub fn recording_dismiss(app: AppHandle) -> Status {
    change(&app, |inner| inner.recorder.dismiss()).1
}

/// Saves the last minutes, as many as the settings say.
#[tauri::command(async)]
pub fn recording_save(app: AppHandle) -> Result<Status, String> {
    let status = save(&app);
    match status.saved.as_ref().and_then(|s| s.problem.clone()) {
        Some(problem) => Err(problem),
        None => Ok(status),
    }
}

/// Keeps everything from now on, or stops doing that.
#[tauri::command(async)]
pub fn recording_hold(app: AppHandle, on: bool) -> Result<Status, String> {
    if !on {
        picture_of_now(&app, Why::End);
    }
    let (result, status, written) = change_written(&app, |inner| {
        inner.recorder.hold(on, platform::clock(), wall_ms())
    });
    if !written {
        return Err("Could not write that to the disk. It is tried again.".to_string());
    }
    result.map(|()| status)
}

/// Deletes what is in the buffer and not kept.
#[tauri::command(async)]
pub fn recording_discard(app: AppHandle) -> Status {
    change_written(&app, |inner| inner.recorder.discard()).1
}

#[tauri::command(async)]
pub fn recording_set_settings(app: AppHandle, settings: Settings) -> Result<Status, String> {
    let refused = |error: serde_json::Error| format!("Could not save the settings: {error}");
    let (result, status, written) = change_written(&app, |inner| {
        let (saved, file, bytes) = settings.encoded(inner.recorder.root()).map_err(refused)?;
        inner.recorder.disk().push(Job::Replace {
            file,
            bytes,
            ends_capture: false,
        });
        // They apply at once, however long the disk takes.
        inner.recorder.set_lookback(saved.buffer_ms());
        if !saved.keep_sessions {
            inner.recorder.end_sessions();
        }
        if saved.exclude_apps != inner.settings.exclude_apps {
            inner.recorder.exclusions_changed(platform::clock());
        }
        inner.settings = saved;
        Ok::<_, String>(())
    });
    if !written {
        return Err("The settings apply, but could not be saved yet. It is tried again.".into());
    }
    result.map(|()| status)
}

/// Everything kept, newest first.
#[tauri::command(async)]
pub fn recording_list(shared: State<'_, Shared>) -> Vec<Recording> {
    // A key store that was locked at the start of the app may be open by now.
    let _ = shared.load(false);
    lock(&shared.inner).recorder.list(platform::clock())
}

#[tauri::command(async)]
pub fn recording_open(shared: State<'_, Shared>, id: String) -> Result<Playback, String> {
    lock(&shared.inner)
        .recorder
        .playback(&id, platform::clock())
}

/// One picture as the bytes of its PNG or JPEG file. The page keeps it in memory, so no copy lands in the web view's
/// cache.
#[tauri::command(async)]
pub fn recording_frame(shared: State<'_, Shared>, id: String, n: u32) -> Result<Response, String> {
    let picture = lock(&shared.inner).recorder.picture(&id, n)?;
    picture.open().map(Response::new)
}

/// Whether something stays until the user deletes it, or goes on its date.
#[tauri::command(async)]
pub fn recording_set_forever(app: AppHandle, id: String, on: bool) -> Result<Status, String> {
    let (result, status, written) =
        change_written(&app, |inner| inner.recorder.set_forever(&id, on));
    if !written {
        return Err("Could not write that to the disk. It is tried again.".to_string());
    }
    result.map(|()| status)
}

#[tauri::command(async)]
pub fn recording_delete(app: AppHandle, id: String) -> Result<Status, String> {
    let (result, status, written) = change_written(&app, |inner| inner.recorder.delete(&id));
    timelapse::sweep(&app);
    if !written {
        return Err("Not all of it could be deleted from the disk yet. It is tried again.".into());
    }
    result.map(|()| status)
}

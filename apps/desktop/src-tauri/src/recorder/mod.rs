//! The screen recorder: a timelapse of one screen or window the user picked, kept on this computer.
//!
//! It starts only from `recording_start`, never by itself, and never talks to the tracker or the network. While it
//! runs, a small window that stays on top says so.

#[cfg(windows)]
#[path = "windows.rs"]
mod platform;
mod session;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{mpsc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::webview::PageLoadEvent;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewWindow, WebviewWindowBuilder,
};

use platform::Target;
use session::{
    Active, End, Ended, Grab, Miss, PausedBy, Playback, Recorder, Recording, Surface, SurfaceKind,
    INTERVAL_MS, LIMIT_BYTES,
};

pub(crate) const INDICATOR_LABEL: &str = "indicator";
pub(crate) const STATUS_EVENT: &str = "recording://status";
const INDICATOR_MARGIN: i32 = 16;
const INDICATOR_WAIT: Duration = Duration::from_secs(10);

#[cfg(not(windows))]
mod platform {
    use super::session::{Clock, Grab};
    use super::Source;

    pub const SUPPORTED: bool = false;
    pub enum Target {}

    pub fn clock() -> Clock {
        Clock {
            total_ms: 0,
            awake_ms: 0,
        }
    }

    pub fn sources() -> Vec<(Source, Target)> {
        Vec::new()
    }

    pub fn grab(target: &Target) -> Grab {
        match *target {}
    }

    pub fn show_on_every_desktop(_: &tauri::WebviewWindow) {}
}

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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Status {
    /// Grows with every status, so an answer that arrives late can be told from a newer one.
    rev: u64,
    supported: bool,
    active: Option<Active>,
    ended: Option<Ended>,
    used_bytes: u64,
    limit_bytes: u64,
    interval_ms: u64,
    folder: String,
}

/// What the tray shows about recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Light {
    Off,
    On,
    /// On, but there is nothing to take a picture of right now.
    Waiting,
    Paused,
    /// It ended without being asked to, and the user has not dismissed that yet.
    Ended,
}

impl Status {
    pub(crate) fn light(&self) -> Light {
        match &self.active {
            Some(active) if active.paused_by.is_some() => Light::Paused,
            Some(active) if active.missing.is_some() => Light::Waiting,
            Some(_) => Light::On,
            None if self.ended.is_some() => Light::Ended,
            None => Light::Off,
        }
    }
}

pub struct Shared {
    recorder: Mutex<(Recorder, u64)>,
    changed: Condvar,
    /// The last status that was sent. Held while sending, so windows and tray see them in order. Never taken on the
    /// main thread, because sending waits for it.
    sent: Mutex<u64>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, (Recorder, u64)> {
        self.recorder
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn status(&self) -> Status {
        let mut guard = self.lock();
        guard.1 += 1;
        let (recorder, rev) = &*guard;
        Status {
            rev: *rev,
            supported: platform::SUPPORTED,
            active: recorder.active(platform::clock()),
            ended: recorder.ended().cloned(),
            used_bytes: recorder.used(),
            limit_bytes: recorder.limit(),
            interval_ms: INTERVAL_MS,
            folder: recorder.root().to_string_lossy().into_owned(),
        }
    }
}

pub fn init(app: &AppHandle) -> tauri::Result<()> {
    let root = app.path().app_local_data_dir()?.join("recordings");
    app.manage(Shared {
        recorder: Mutex::new((Recorder::new(root, LIMIT_BYTES), 0)),
        changed: Condvar::new(),
        sent: Mutex::new(0),
    });
    Ok(())
}

/// Saves the end of a running recording. Runs on the main thread while the app closes, so it tells nobody.
pub fn shutdown(app: &AppHandle) {
    if let Some(shared) = app.try_state::<Shared>() {
        shared.lock().0.stop(End::AppQuit, platform::clock());
    }
}

/// Applies a change and tells the windows and the tray. Must not be called on the main thread.
pub(crate) fn change(app: &AppHandle, apply: impl FnOnce(&mut Recorder)) -> Status {
    let shared = app.state::<Shared>();
    apply(&mut shared.lock().0);
    shared.changed.notify_all();
    publish(app)
}

pub(crate) fn pause(app: &AppHandle) -> Status {
    change(app, |r| r.pause(PausedBy::User, platform::clock()))
}

pub(crate) fn resume(app: &AppHandle) -> Status {
    change(app, |r| r.resume(platform::clock()))
}

pub(crate) fn stop(app: &AppHandle) -> Status {
    change(app, |r| r.stop(End::User, platform::clock()))
}

fn publish(app: &AppHandle) -> Status {
    let shared = app.state::<Shared>();
    let status = shared.status();
    let mut sent = shared
        .sent
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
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

/// Takes the pictures for one recording, and ends with it.
fn run(app: &AppHandle, id: &str, target: &Target) {
    let shared = app.state::<Shared>();
    loop {
        let mut guard = shared.lock();
        let now = loop {
            let now = platform::clock();
            let wait = match guard.0.next_frame(id, now) {
                None => return,
                Some(Some(0)) => break now,
                Some(Some(ms)) => Duration::from_millis(ms),
                Some(None) => Duration::from_secs(60),
            };
            guard = match shared.changed.wait_timeout(guard, wait) {
                Ok((guard, _)) => guard,
                Err(poisoned) => poisoned.into_inner().0,
            };
        };
        let tick = guard.0.begin_tick(now);
        drop(guard);
        if let Some(tick) = tick {
            // The lock is free meanwhile, so a pause never waits for a picture or for the disk.
            let picture = catch_unwind(AssertUnwindSafe(|| platform::grab(target)))
                .unwrap_or(Grab::Miss(Miss::Failed));
            let picture = tick.in_time(picture, platform::clock());
            // After a pause or stop the picture does not even reach the disk.
            let wanted = shared.lock().0.wants(&tick);
            let saved = if wanted { tick.save(&picture) } else { Ok(()) };
            shared.lock().0.end_tick(tick, picture, saved);
        }
        publish(app);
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
pub fn recording_sources() -> Result<Vec<Source>, String> {
    if !platform::SUPPORTED {
        return Err("Recording works on Windows only for now.".to_string());
    }
    Ok(platform::sources().into_iter().map(|s| s.0).collect())
}

#[tauri::command(async)]
pub fn recording_start(app: AppHandle, source: String) -> Result<Status, String> {
    let (picked, target) = platform::sources()
        .into_iter()
        .find(|(known, _)| known.id == source)
        .ok_or_else(|| "That screen or window is no longer there. Pick again.".to_string())?;
    let surface = Surface {
        kind: picked.kind,
        name: picked.name,
        app: picked.app,
    };
    // No picture is taken before the indicator is on the screen.
    let window = indicator(&app)?;
    let started_at = chrono::Utc::now().timestamp_millis();
    let started = app
        .state::<Shared>()
        .lock()
        .0
        .start(surface, platform::clock(), started_at);
    let id = started?;
    publish(&app);
    let running = show_indicator(&window)
        .map_err(|error| format!("Could not show the recording indicator: {error}"))
        .and_then(|()| {
            let (app, id) = (app.clone(), id.clone());
            std::thread::Builder::new()
                .name("recorder".to_string())
                .spawn(move || run(&app, &id, &target))
                .map_err(|error| format!("Could not start the recorder: {error}"))
        });
    if let Err(error) = running {
        change(&app, |recorder| {
            recorder.stop(End::User, platform::clock());
            let _ = recorder.delete(&id);
        });
        return Err(error);
    }
    // Also hides the indicator again if the recording was stopped while it was being shown.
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

/// The user has read why the last recording ended.
#[tauri::command(async)]
pub fn recording_dismiss(app: AppHandle) -> Status {
    change(&app, Recorder::dismiss)
}

#[tauri::command(async)]
pub fn recording_list(shared: State<'_, Shared>) -> Result<Vec<Recording>, String> {
    shared.lock().0.list()
}

#[tauri::command(async)]
pub fn recording_open(shared: State<'_, Shared>, id: String) -> Result<Playback, String> {
    shared.lock().0.playback(&id)
}

/// One frame as JPEG bytes. The page keeps it in memory, so no copy lands in the web view's cache.
#[tauri::command(async)]
pub fn recording_frame(shared: State<'_, Shared>, id: String, n: u32) -> Result<Response, String> {
    let file = shared.lock().0.frame_file(&id, n)?;
    let jpeg = std::fs::read(file).map_err(|_| "This picture is missing or cannot be read.")?;
    Ok(Response::new(jpeg))
}

#[tauri::command(async)]
pub fn recording_delete(app: AppHandle, id: String) -> Result<Status, String> {
    let mut result = Ok(());
    let status = change(&app, |recorder| result = recorder.delete(&id));
    result.map(|()| status)
}

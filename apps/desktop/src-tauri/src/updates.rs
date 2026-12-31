//! The app updates itself. Shortly after it starts, and every six hours, it asks GitHub's latest release for a newer
//! version, downloads it and checks its signature against the key in `tauri.conf.json`. It installs while nobody is
//! looking (no window shown, nothing recorded), or when asked to in Settings. Windows only: no other system has a
//! published build, and a development build never replaces itself.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{recorder, webviews};

const EVENT: &str = "app://update";
const FILE: &str = "update.json";
/// Long enough for the first window to be up.
const FIRST: Duration = Duration::from_secs(20);
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// This build does not update itself.
    Off,
    /// Not looked yet.
    Unknown,
    Checking,
    Current,
    Downloading,
    /// Downloaded and verified, waiting to be installed.
    Ready,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UpdateStatus {
    state: State,
    /// The newer version, while one is downloading or ready.
    version: Option<String>,
}

struct Inner {
    status: UpdateStatus,
    ready: Option<(Update, Vec<u8>)>,
}

static INNER: Mutex<Inner> = Mutex::new(Inner {
    status: UpdateStatus {
        state: State::Off,
        version: None,
    },
    ready: None,
});

fn inner() -> MutexGuard<'static, Inner> {
    INNER.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What has to survive the restart an update causes.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// The version last installed without being asked. It is not tried a second time, so a release that does not
    /// change the version can never restart the app over and over.
    tried: Option<String>,
    /// The app was in the tray when it was replaced, so it comes back there.
    stay_hidden: bool,
}

impl Kept {
    fn load(file: &Path) -> Self {
        serde_json::from_slice(&fs::read(file).unwrap_or_default()).unwrap_or_default()
    }

    fn save(&self, file: &Path) -> std::io::Result<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(file, serde_json::to_vec(self)?)
    }
}

fn kept_file(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_local_data_dir()
        .ok()
        .map(|dir| dir.join(FILE))
}

/// Whether this start should open no window. Answers yes only once.
pub(crate) fn take_stay_hidden(app: &AppHandle) -> bool {
    let Some(file) = kept_file(app) else {
        return false;
    };
    let mut kept = Kept::load(&file);
    let hidden = kept.stay_hidden;
    if hidden {
        kept.stay_hidden = false;
        // If it cannot be written the window stays closed once more, which the tray icon makes harmless.
        let _ = kept.save(&file);
    }
    hidden
}

fn configured(app: &AppHandle) -> bool {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|updater| updater.get("pubkey"))
        .and_then(|key| key.as_str())
        .is_some_and(|key| !key.is_empty())
}

/// Starts looking for updates, if this build can install them.
pub(crate) fn start(app: &AppHandle) {
    if !cfg!(windows) || cfg!(debug_assertions) || !configured(app) {
        return;
    }
    inner().status.state = State::Unknown;
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("updates".into())
        .spawn(move || {
            std::thread::sleep(FIRST);
            loop {
                tauri::async_runtime::block_on(check(&app));
                std::thread::sleep(EVERY);
            }
        });
    if let Err(error) = spawned {
        eprintln!("parallax-desktop: cannot look for updates: {error}");
    }
}

fn set(app: &AppHandle, state: State, version: Option<String>) {
    let status = UpdateStatus { state, version };
    let changed = {
        let mut inner = inner();
        let changed = inner.status != status;
        inner.status = status.clone();
        changed
    };
    if changed {
        let _ = app.emit(EVENT, status);
    }
}

async fn check(app: &AppHandle) {
    let ready = {
        let mut inner = inner();
        if matches!(inner.status.state, State::Checking | State::Downloading) {
            return;
        }
        let ready = inner
            .ready
            .as_ref()
            .map(|(update, _)| update.version.clone());
        if ready.is_none() {
            inner.status.state = State::Checking;
        }
        ready
    };
    if ready.is_none() {
        let status = update_status();
        let _ = app.emit(EVENT, status);
    }
    match fetch(app, ready.as_deref()).await {
        Ok(Some(found)) => {
            let version = found.0.version.clone();
            inner().ready = Some(found);
            set(app, State::Ready, Some(version));
        }
        // Nothing newer than what is already waiting.
        Ok(None) if ready.is_some() => {}
        Ok(None) => set(app, State::Current, None),
        Err(error) => {
            eprintln!("parallax-desktop: could not update: {error}");
            if ready.is_none() {
                set(app, State::Failed, None);
            }
        }
    }
}

/// A newer version than the running one and than `ready`, downloaded. The plugin refuses a file whose signature does
/// not match.
async fn fetch(
    app: &AppHandle,
    ready: Option<&str>,
) -> Result<Option<(Update, Vec<u8>)>, tauri_plugin_updater::Error> {
    let quit = app.clone();
    let updater = app
        .updater_builder()
        // The installer ends this process itself, so the recorder is closed here.
        .on_before_exit(move || recorder::shutdown(&quit))
        .build()?;
    let Some(update) = updater.check().await? else {
        return Ok(None);
    };
    if ready == Some(update.version.as_str()) {
        return Ok(None);
    }
    if ready.is_none() {
        set(app, State::Downloading, Some(update.version.clone()));
    }
    let bytes = update.download(|_, _| {}, || {}).await?;
    Ok(Some((update, bytes)))
}

/// Replaces the app and restarts it. On success this does not return.
fn install(app: &AppHandle, asked: bool) -> Result<(), String> {
    if recorder::holds_pictures(app) {
        return Err("Turn recording off first. Restarting would drop what it holds.".to_string());
    }
    let Some((update, bytes)) = inner().ready.take() else {
        return Err("There is no update to install.".to_string());
    };
    let file = kept_file(app);
    let mut kept = file.as_deref().map(Kept::load).unwrap_or_default();
    if !asked && kept.tried.as_deref() == Some(update.version.as_str()) {
        inner().ready = Some((update, bytes));
        return Ok(());
    }
    kept.tried = Some(update.version.clone());
    kept.stay_hidden = !asked;
    let saved = file.as_deref().map(|file| kept.save(file));
    if !matches!(saved, Some(Ok(()))) && !asked {
        inner().ready = Some((update, bytes));
        return Err("Could not note the update, so it waits for a click.".to_string());
    }
    let result = update.install(&bytes);
    // Only reached when the installer did not start.
    if let Some(file) = file.as_deref() {
        kept.stay_hidden = false;
        let _ = kept.save(file);
    }
    inner().ready = Some((update, bytes));
    result.map_err(|error| format!("Could not start the installer: {error}"))
}

/// Installs a waiting update while nobody is looking. The status poller calls this.
pub(crate) fn tick(app: &AppHandle) {
    if inner().ready.is_none() || webviews::any_in_use(app) || recorder::holds_pictures(app) {
        return;
    }
    if let Err(error) = install(app, false) {
        eprintln!("parallax-desktop: {error}");
    }
}

#[tauri::command]
pub(crate) fn update_status() -> UpdateStatus {
    inner().status.clone()
}

#[tauri::command]
pub(crate) async fn update_check(app: AppHandle) -> UpdateStatus {
    if inner().status.state != State::Off {
        check(&app).await;
    }
    update_status()
}

#[tauri::command(async)]
pub(crate) fn update_install(app: AppHandle) -> Result<(), String> {
    install(&app, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_kept_over_a_restart_survives_a_damaged_file() {
        let dir = std::env::temp_dir().join(format!("parallax-update-{}", uuid::Uuid::new_v4()));
        let file = dir.join(FILE);
        assert_eq!(Kept::load(&file), Kept::default());
        let kept = Kept {
            tried: Some("1.2.3".into()),
            stay_hidden: true,
        };
        kept.save(&file).unwrap();
        assert_eq!(Kept::load(&file), kept);
        fs::write(&file, b"not json").unwrap();
        assert_eq!(Kept::load(&file), Kept::default());
        fs::remove_dir_all(dir).unwrap();
    }
}

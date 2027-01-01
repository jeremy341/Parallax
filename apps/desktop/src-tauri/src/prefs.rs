//! The choices made in the app about its own extras (shortcuts, alerts and the like), in one small file in the app's
//! local data folder. Nothing in it leaves this computer.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use tauri::{AppHandle, Manager};

const FILE: &str = "prefs.json";

/// Held while the file is read and written back.
static STORE: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub snapshot: SnapshotPrefs,
    pub timer: crate::timer::Lengths,
    pub alerts: crate::alerts::AlertPrefs,
    pub float: crate::floating::FloatPrefs,
    pub pause: PausePrefs,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SnapshotPrefs {
    /// Takes a snapshot from anywhere. Off until set.
    pub shortcut: Option<String>,
    /// What the shortcut takes: "front" (the window in front) or "screen" (the main screen).
    pub takes: String,
    /// The person has read what a snapshot keeps and where.
    pub intro_seen: bool,
}

impl Default for SnapshotPrefs {
    fn default() -> Self {
        Self {
            shortcut: None,
            takes: "front".to_string(),
            intro_seen: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PausePrefs {
    /// Pauses and resumes tracking from anywhere. Off until set.
    pub shortcut: Option<String>,
    /// "half_hour", "hour" or "tomorrow".
    pub duration: String,
}

impl Default for PausePrefs {
    fn default() -> Self {
        Self {
            shortcut: None,
            duration: "half_hour".to_string(),
        }
    }
}

fn locked() -> MutexGuard<'static, ()> {
    STORE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The app's own folder for what it keeps on this computer.
pub(crate) fn folder(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map_err(|_| "The app's data folder could not be found.".to_string())
}

/// A file of settings or history; a missing or unreadable one reads as the defaults.
pub(crate) fn read_json<T: DeserializeOwned + Default>(file: &Path) -> T {
    let bytes = fs::read(file).unwrap_or_default();
    serde_json::from_slice(&bytes).unwrap_or_default()
}

/// Writes beside and renames, so a crash leaves the old file or the new one.
pub(crate) fn write_json<T: Serialize>(file: &Path, value: &T) -> Result<(), String> {
    let failed = |_| "Could not save that.".to_string();
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    let part = file.with_extension("tmp");
    let bytes = serde_json::to_vec_pretty(value).map_err(|_| "Could not save that.".to_string())?;
    fs::write(&part, bytes).map_err(failed)?;
    fs::rename(part, file).map_err(failed)
}

pub(crate) fn get(app: &AppHandle) -> Prefs {
    let _store = locked();
    folder(app)
        .map(|dir| read_json(&dir.join(FILE)))
        .unwrap_or_default()
}

pub(crate) fn change<T>(app: &AppHandle, edit: impl FnOnce(&mut Prefs) -> T) -> Result<T, String> {
    let _store = locked();
    let file = folder(app)?.join(FILE);
    let mut prefs: Prefs = read_json(&file);
    let out = edit(&mut prefs);
    write_json(&file, &prefs)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_or_broken_file_is_the_defaults_and_shortcuts_start_off() {
        let dir = std::env::temp_dir().join(format!("parallax-prefs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join(FILE);
        let prefs: Prefs = read_json(&file);
        assert_eq!(prefs, Prefs::default());
        assert!(prefs.snapshot.shortcut.is_none());
        write_json(&file, &prefs).unwrap();
        fs::write(&file, "{\"snapshot\":").unwrap();
        assert_eq!(read_json::<Prefs>(&file), Prefs::default());
        let _ = fs::remove_dir_all(dir);
    }
}

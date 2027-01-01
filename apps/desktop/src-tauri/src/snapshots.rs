//! Devlog snapshots: a picture of a screen or window with the project, branch, newest commit and a note. Taken only
//! when asked, shown before it is kept, kept as ordinary files in the app's data folder and never sent anywhere. The
//! picture itself is taken by the recorder's rules (`recorder/snapshot.rs`).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, Manager};

use crate::recorder::snapshot::{self, Picture, Wanted};
use crate::{bridge, prefs, recorder, repo, shortcuts, webviews};

const FOLDER: &str = "snapshots";
/// How far back the tracker's log is looked at for the project being worked on.
const PROJECT_REACH_MS: i64 = 30 * 60_000;
const NOTE_CHARS: usize = 2_000;
pub(crate) const PENDING_EVENT: &str = "snapshot://pending";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Snapshot {
    pub id: String,
    /// Unix milliseconds
    pub at_ms: i64,
    pub project: Option<String>,
    #[serde(flatten)]
    pub about: repo::About,
    pub note: String,
    /// `screen` or `window`, and the program of a window
    pub kind: String,
    pub app: Option<String>,
    pub width: u32,
    pub height: u32,
    /// `png` or `jpg`
    pub file: String,
}

/// A picture that is shown and not yet kept. It exists only in memory.
struct Pending {
    about: Snapshot,
    file: Vec<u8>,
}

static PENDING: Mutex<Option<Pending>> = Mutex::new(None);

fn pending() -> MutexGuard<'static, Option<Pending>> {
    PENDING.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn folder(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(prefs::folder(app)?.join(FOLDER))
}

/// An id names a file, so it is only ever digits, letters and dashes.
fn valid(id: &str) -> Result<&str, String> {
    let ok = !id.is_empty()
        && id.len() <= 40
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    ok.then_some(id)
        .ok_or_else(|| "That snapshot does not exist.".to_string())
}

fn new_id(at_ms: i64) -> String {
    let when = chrono::DateTime::from_timestamp_millis(at_ms)
        .unwrap_or_default()
        .with_timezone(&chrono::Local);
    let tail: String = uuid::Uuid::new_v4()
        .simple()
        .to_string()
        .chars()
        .take(6)
        .collect();
    format!("{}-{tail}", when.format("%Y%m%d-%H%M%S"))
}

fn info_file(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.json"))
}

/// Everything kept, newest first. A file that cannot be read is left out.
pub(crate) fn list(dir: &Path) -> Vec<Snapshot> {
    let mut all: Vec<Snapshot> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
        .filter_map(|entry| fs::read(entry.path()).ok())
        .filter_map(|bytes| serde_json::from_slice::<Snapshot>(&bytes).ok())
        .filter(|snapshot| valid(&snapshot.id).is_ok())
        .collect();
    all.sort_by(|a, b| b.at_ms.cmp(&a.at_ms).then_with(|| b.id.cmp(&a.id)));
    all
}

fn found(dir: &Path, id: &str) -> Result<Snapshot, String> {
    let bytes =
        fs::read(info_file(dir, valid(id)?)).map_err(|_| "That snapshot is gone.".to_string())?;
    serde_json::from_slice(&bytes).map_err(|_| "That snapshot cannot be read.".to_string())
}

/// The picture's file, which has to be one this app named.
fn picture_of(dir: &Path, snapshot: &Snapshot) -> Result<PathBuf, String> {
    let named = format!("{}.{}", valid(&snapshot.id)?, snapshot.file);
    if !matches!(snapshot.file.as_str(), "png" | "jpg") {
        return Err("That snapshot cannot be read.".to_string());
    }
    Ok(dir.join(named))
}

/// Writes the picture first, so that a description never names a picture that is not there.
fn save(dir: &Path, snapshot: &Snapshot, file: &[u8]) -> Result<(), String> {
    let failed = || "Could not save the snapshot.".to_string();
    fs::create_dir_all(dir).map_err(|_| failed())?;
    let picture = picture_of(dir, snapshot)?;
    fs::write(&picture, file).map_err(|_| failed())?;
    if let Err(error) = prefs::write_json(&info_file(dir, &snapshot.id), snapshot) {
        let _ = fs::remove_file(picture);
        return Err(error);
    }
    Ok(())
}

fn delete(dir: &Path, id: &str) -> Result<(), String> {
    let snapshot = found(dir, id)?;
    let failed = |_| "Could not delete the snapshot.".to_string();
    let gone = |result: std::io::Result<()>| match result {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    };
    gone(fs::remove_file(picture_of(dir, &snapshot)?)).map_err(failed)?;
    gone(fs::remove_file(info_file(dir, id))).map_err(failed)
}

/// Takes a picture and holds it until it is kept or discarded. The one before, if not kept, goes.
fn capture(app: &AppHandle, wanted: Wanted) -> Result<Snapshot, String> {
    let Picture {
        file,
        width,
        height,
        kind,
        app: program,
    } = snapshot::take(app, wanted)?;
    let at_ms = chrono::Utc::now().timestamp_millis();
    let project = recorder::last_project(at_ms - PROJECT_REACH_MS);
    let about = project
        .as_ref()
        .and_then(|id| repo::roots(&bridge::data_dir()).remove(id))
        .map(|root| repo::about(&root))
        .unwrap_or_default();
    let snapshot = Snapshot {
        id: new_id(at_ms),
        at_ms,
        project,
        about,
        note: String::new(),
        kind: kind.to_string(),
        app: program,
        width,
        height,
        file: if file.starts_with(&[0x89]) {
            "png"
        } else {
            "jpg"
        }
        .to_string(),
    };
    *pending() = Some(Pending {
        about: snapshot.clone(),
        file,
    });
    Ok(snapshot)
}

/// A picture of the screen would have the app's own window in front of what was meant, so it steps aside first.
fn step_aside(app: &AppHandle, source: &str) -> Option<tauri::WebviewWindow> {
    let window = app.get_webview_window(webviews::MAIN_LABEL)?;
    let in_the_way = source.starts_with("screen:")
        && window.is_visible().unwrap_or(false)
        && !window.is_minimized().unwrap_or(false);
    (in_the_way && window.minimize().is_ok()).then_some(window)
}

pub(crate) fn from_shortcut(app: &AppHandle) {
    let takes = prefs::get(app).snapshot.takes;
    let wanted = if takes == "screen" {
        Wanted::MainScreen
    } else {
        Wanted::Front
    };
    match capture(app, wanted) {
        Ok(_) => {
            if let Err(error) = webviews::open_main(app, Some("/snapshots")) {
                eprintln!("parallax-desktop: {error}");
            }
            let _ = app.emit(PENDING_EVENT, ());
        }
        Err(why) => crate::notice::post(app, "Snapshot not taken", &why, "/snapshots"),
    }
}

#[tauri::command]
pub async fn snapshot_take(app: AppHandle, source: String) -> Result<Snapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let stepped = step_aside(&app, &source);
        if stepped.is_some() {
            // The window fades out before the screen is clear of it.
            std::thread::sleep(Duration::from_millis(400));
        }
        let taken = capture(&app, Wanted::Id(&source));
        if let Some(window) = stepped {
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
        taken
    })
    .await
    .map_err(|_| "The picture could not be taken.".to_string())?
}

/// The picture that waits to be kept, if there is one.
#[tauri::command]
pub fn snapshot_pending() -> Option<Snapshot> {
    pending().as_ref().map(|held| held.about.clone())
}

#[tauri::command]
pub fn snapshot_pending_picture() -> Result<Response, String> {
    let held = pending();
    let held = held
        .as_ref()
        .ok_or_else(|| "No picture is waiting.".to_string())?;
    Ok(Response::new(held.file.clone()))
}

#[tauri::command(async)]
pub fn snapshot_keep(app: AppHandle, note: String) -> Result<Snapshot, String> {
    let dir = folder(&app)?;
    let mut held = pending();
    let waiting = held
        .as_ref()
        .ok_or_else(|| "No picture is waiting.".to_string())?;
    let mut snapshot = waiting.about.clone();
    snapshot.note = note.trim().chars().take(NOTE_CHARS).collect();
    save(&dir, &snapshot, &waiting.file)?;
    *held = None;
    Ok(snapshot)
}

#[tauri::command]
pub fn snapshot_discard() {
    *pending() = None;
}

#[tauri::command(async)]
pub fn snapshot_list(app: AppHandle) -> Result<Vec<Snapshot>, String> {
    Ok(list(&folder(&app)?))
}

#[tauri::command(async)]
pub fn snapshot_picture(app: AppHandle, id: String) -> Result<Response, String> {
    let dir = folder(&app)?;
    let file = picture_of(&dir, &found(&dir, &id)?)?;
    let bytes = fs::read(file).map_err(|_| "The picture is gone.".to_string())?;
    Ok(Response::new(bytes))
}

#[tauri::command(async)]
pub fn snapshot_delete(app: AppHandle, id: String) -> Result<(), String> {
    delete(&folder(&app)?, &id)
}

/// Copies the picture to the Downloads folder and says where.
#[tauri::command(async)]
pub fn snapshot_save_copy(app: AppHandle, id: String) -> Result<String, String> {
    let dir = folder(&app)?;
    let from = picture_of(&dir, &found(&dir, &id)?)?;
    let downloads = app
        .path()
        .download_dir()
        .map_err(|_| "Your Downloads folder could not be found.".to_string())?;
    let name = from
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let to = downloads.join(format!("parallax-{name}"));
    fs::copy(&from, &to).map_err(|_| "Could not save a copy.".to_string())?;
    Ok(to.to_string_lossy().into_owned())
}

#[tauri::command(async)]
pub fn snapshot_open_folder(app: AppHandle) -> Result<(), String> {
    let dir = folder(&app)?;
    fs::create_dir_all(&dir).map_err(|_| "Could not open the folder.".to_string())?;
    open::that(dir).map_err(|_| "Could not open the folder.".to_string())
}

#[derive(Debug, Serialize)]
pub struct Settings {
    pub shortcut: Option<String>,
    pub takes: String,
    pub intro_seen: bool,
    /// Why the shortcut does not work.
    pub problem: Option<String>,
    pub folder: String,
    pub keys: &'static [&'static str],
}

fn settings(app: &AppHandle) -> Result<Settings, String> {
    let snapshot = prefs::get(app).snapshot;
    Ok(Settings {
        shortcut: snapshot.shortcut,
        takes: snapshot.takes,
        intro_seen: snapshot.intro_seen,
        problem: shortcuts::snapshot_problem(),
        folder: folder(app)?.to_string_lossy().into_owned(),
        keys: &shortcuts::SNAPSHOT_KEYS,
    })
}

#[tauri::command(async)]
pub fn snapshot_settings(app: AppHandle) -> Result<Settings, String> {
    settings(&app)
}

#[tauri::command(async)]
pub fn snapshot_set_settings(
    app: AppHandle,
    shortcut: Option<String>,
    takes: String,
    intro_seen: bool,
) -> Result<Settings, String> {
    let offered = |keys: &String| shortcuts::SNAPSHOT_KEYS.contains(&keys.as_str());
    if shortcut.as_ref().is_some_and(|keys| !offered(keys))
        || !matches!(takes.as_str(), "front" | "screen")
    {
        return Err("That choice is not offered.".to_string());
    }
    prefs::change(&app, |prefs| {
        prefs.snapshot.shortcut = shortcut;
        prefs.snapshot.takes = takes;
        prefs.snapshot.intro_seen = intro_seen;
    })?;
    shortcuts::apply(&app);
    settings(&app)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(id: &str, at_ms: i64, note: &str) -> Snapshot {
        Snapshot {
            id: id.to_string(),
            at_ms,
            project: Some("o/app".to_string()),
            note: note.to_string(),
            kind: "window".to_string(),
            file: "png".to_string(),
            ..Snapshot::default()
        }
    }

    #[test]
    fn a_snapshot_is_kept_listed_and_deleted_with_its_picture() {
        let dir = std::env::temp_dir().join(format!("parallax-snapshots-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        save(
            &dir,
            &snapshot("20270101-100000-aaaaaa", 1, "first"),
            b"one",
        )
        .unwrap();
        save(
            &dir,
            &snapshot("20270101-110000-bbbbbb", 2, "second"),
            b"two",
        )
        .unwrap();
        fs::write(dir.join("junk.json"), "{").unwrap();
        let all = list(&dir);
        assert_eq!(
            all.iter().map(|s| s.note.as_str()).collect::<Vec<_>>(),
            ["second", "first"]
        );
        assert_eq!(
            fs::read(picture_of(&dir, &all[0]).unwrap()).unwrap(),
            b"two"
        );
        delete(&dir, &all[0].id).unwrap();
        assert!(!dir.join("20270101-110000-bbbbbb.png").exists());
        assert_eq!(list(&dir).len(), 1);
        assert!(delete(&dir, "../prefs").is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_description_cannot_name_another_file() {
        let dir = Path::new("x");
        let mut odd = snapshot("20270101-100000-aaaaaa", 1, "");
        odd.file = "../../secret".to_string();
        assert!(picture_of(dir, &odd).is_err());
        assert!(valid("..\\x").is_err() && valid("").is_err());
        assert!(valid(&new_id(0)).is_ok());
    }
}

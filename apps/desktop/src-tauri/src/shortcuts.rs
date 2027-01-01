//! The global shortcuts of the app. The recorder registers its own while capture is on; the others are registered while
//! the person has set them. The one plugin handler sorts out which was pressed.

use std::str::FromStr;
use std::sync::{Mutex, PoisonError};

use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt as _, Shortcut, ShortcutState};

use crate::{prefs, recorder, snapshots};

/// What can be picked for the snapshot shortcut.
pub const SNAPSHOT_KEYS: [&str; 3] = ["Ctrl+Alt+F8", "Ctrl+Shift+F8", "Alt+F8"];

/// The shortcuts registered here, by what they do, and what went wrong.
struct Held {
    snapshot: Option<String>,
    snapshot_problem: Option<String>,
}

static HELD: Mutex<Held> = Mutex::new(Held {
    snapshot: None,
    snapshot_problem: None,
});

fn is(pressed: &Shortcut, held: &Option<String>) -> bool {
    held.as_deref()
        .and_then(|keys| Shortcut::from_str(keys).ok())
        .is_some_and(|keys| keys == *pressed)
}

pub(crate) fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            let app = app.clone();
            let shortcut = *shortcut;
            tauri::async_runtime::spawn_blocking(move || {
                let snapshot = {
                    let held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
                    is(&shortcut, &held.snapshot)
                };
                if snapshot {
                    snapshots::from_shortcut(&app);
                } else {
                    recorder::save(&app);
                }
            });
        })
        .build()
}

/// Brings one registration in line with what is wanted, and says why it did not work.
fn set(app: &AppHandle, held: &mut Option<String>, wanted: Option<String>) -> Option<String> {
    if let Some(keys) = held.take() {
        let _ = app.global_shortcut().unregister(keys.as_str());
    }
    let keys = wanted?;
    if app.global_shortcut().register(keys.as_str()).is_err() {
        return Some(format!(
            "{keys} does not work, because another program uses it."
        ));
    }
    *held = Some(keys);
    None
}

/// Registers what the settings say. At the start of the app and after every change.
pub(crate) fn apply(app: &AppHandle) {
    let prefs = prefs::get(app);
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let held = &mut *held;
    held.snapshot_problem = set(app, &mut held.snapshot, prefs.snapshot.shortcut);
}

pub(crate) fn snapshot_problem() -> Option<String> {
    HELD.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .snapshot_problem
        .clone()
}

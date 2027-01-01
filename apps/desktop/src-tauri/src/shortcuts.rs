//! The global shortcuts of the app. The recorder registers its own while capture is on; the others are registered while
//! the person has set them. The one plugin handler sorts out which was pressed.

use std::str::FromStr;
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt as _, Shortcut, ShortcutState};

use crate::bridge::{self, DaemonStatus};
use crate::{notice, prefs, recorder, snapshots};

/// What can be picked for the snapshot shortcut.
pub const SNAPSHOT_KEYS: [&str; 3] = ["Ctrl+Alt+F8", "Ctrl+Shift+F8", "Alt+F8"];

/// What can be picked for pausing and resuming.
pub const PAUSE_KEYS: [&str; 3] = ["Ctrl+Alt+F9", "Ctrl+Alt+F11", "Ctrl+Shift+F11"];
/// How long the shortcut pauses for, as the tracker names it.
const PAUSES: [&str; 3] = ["half_hour", "hour", "tomorrow"];

/// The shortcuts registered here, by what they do, and what went wrong.
struct Held {
    snapshot: Option<String>,
    snapshot_problem: Option<String>,
    pause: Option<String>,
    pause_problem: Option<String>,
}

static HELD: Mutex<Held> = Mutex::new(Held {
    snapshot: None,
    snapshot_problem: None,
    pause: None,
    pause_problem: None,
});

/// Held over one press, so that two presses pause and then resume.
static TOGGLING: Mutex<()> = Mutex::new(());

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
                let (snapshot, pause) = {
                    let held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
                    (is(&shortcut, &held.snapshot), is(&shortcut, &held.pause))
                };
                if snapshot {
                    snapshots::from_shortcut(&app);
                } else if pause {
                    toggle_pause(&app);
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
    held.pause_problem = set(app, &mut held.pause, prefs.pause.shortcut);
}

pub(crate) fn snapshot_problem() -> Option<String> {
    HELD.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .snapshot_problem
        .clone()
}

/// Pauses tracking, or resumes it if it is paused, and says which: the press may come with no window open.
fn toggle_pause(app: &AppHandle) {
    let _one = TOGGLING.lock().unwrap_or_else(PoisonError::into_inner);
    let paused = bridge::observe().paused_until.is_some();
    let result = tauri::async_runtime::block_on(async {
        if paused {
            bridge::daemon_resume().await
        } else {
            bridge::daemon_pause(prefs::get(app).pause.duration).await
        }
    });
    let (title, line) = pause_words(paused, &result, &chrono::Local);
    notice::post(app, title, &line, "/");
}

fn pause_words<Z: chrono::TimeZone>(
    was_paused: bool,
    result: &Result<DaemonStatus, String>,
    zone: &Z,
) -> (&'static str, String)
where
    Z::Offset: std::fmt::Display,
{
    match result {
        Err(error) => ("Tracking did not change", error.clone()),
        Ok(_) if was_paused => ("Tracking resumed", "Time is counted again.".to_string()),
        Ok(status) => {
            let until = status
                .paused_until
                .and_then(|secs| zone.timestamp_opt(secs as i64, 0).single());
            let line = match until {
                Some(until) => format!("Until {}.", until.format("%H:%M")),
                None => "Nothing is counted while paused.".to_string(),
            };
            ("Tracking paused", line)
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PauseShortcut {
    shortcut: Option<String>,
    duration: String,
    choices: Vec<String>,
    problem: Option<String>,
}

#[tauri::command(async)]
pub fn pause_shortcut_get(app: AppHandle) -> PauseShortcut {
    let prefs = prefs::get(&app).pause;
    let problem = HELD
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .pause_problem
        .clone();
    PauseShortcut {
        shortcut: prefs.shortcut,
        duration: prefs.duration,
        choices: PAUSE_KEYS.map(str::to_string).to_vec(),
        problem,
    }
}

#[tauri::command(async)]
pub fn pause_shortcut_set(
    app: AppHandle,
    shortcut: Option<String>,
    duration: String,
) -> Result<PauseShortcut, String> {
    if shortcut
        .as_deref()
        .is_some_and(|k| !PAUSE_KEYS.contains(&k))
    {
        return Err("Pick one of the offered shortcuts.".to_string());
    }
    if !PAUSES.contains(&duration.as_str()) {
        return Err("Pick how long to pause.".to_string());
    }
    prefs::change(&app, |p| p.pause = prefs::PausePrefs { shortcut, duration })?;
    apply(&app);
    Ok(pause_shortcut_get(app))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_says_what_it_did() {
        let zone = chrono::FixedOffset::east_opt(3600).unwrap();
        let paused = DaemonStatus {
            paused_until: Some(1_798_800_000.0),
            ..DaemonStatus::default()
        };
        let (title, line) = pause_words(false, &Ok(paused.clone()), &zone);
        assert_eq!((title, line.as_str()), ("Tracking paused", "Until 11:40."));
        assert_eq!(pause_words(true, &Ok(paused), &zone).0, "Tracking resumed");
        let off = Err("The tracker is not running.".to_string());
        assert_eq!(
            pause_words(false, &off, &zone).1,
            "The tracker is not running."
        );
    }

    #[test]
    fn the_offered_keys_are_read_and_differ_from_the_snapshot_ones() {
        for keys in PAUSE_KEYS {
            assert!(Shortcut::from_str(keys).is_ok(), "{keys}");
            assert!(!SNAPSHOT_KEYS.contains(&keys));
        }
    }
}

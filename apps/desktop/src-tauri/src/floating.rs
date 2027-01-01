//! The small floating window: today's counted time, the daily target and the focus timer, on top of other windows.
//! Off until turned on in Settings, and its close button turns it off again. It remembers where it was put. It is
//! left out of screen captures, like the recording indicator.

use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, PhysicalPosition, WebviewWindow, WebviewWindowBuilder};

use crate::{prefs, webviews};

pub(crate) const LABEL: &str = "float";
/// The gap to the corner of the screen it starts in.
const MARGIN: i32 = 24;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FloatPrefs {
    pub on: bool,
    /// Where it was last put, in physical pixels.
    pub at: Option<(i32, i32)>,
}

/// Where it was moved to and not yet saved.
static MOVED: Mutex<Option<(i32, i32)>> = Mutex::new(None);
/// Held while the window is created or closed. Never taken on the main thread.
static LIFECYCLE: Mutex<()> = Mutex::new(());

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A screen as the place of the window needs it: corner and size.
type Screen = (i32, i32, u32, u32);

/// Whether the top of a window put there can be reached: enough of it is on one of the screens.
fn reachable(at: (i32, i32), screens: &[Screen]) -> bool {
    let (x, y) = (at.0 + 60, at.1 + 16);
    screens.iter().any(|&(left, top, width, height)| {
        x >= left && y >= top && x < left + width as i32 && y < top + height as i32
    })
}

fn place(window: &WebviewWindow, saved: Option<(i32, i32)>) {
    let screens: Vec<Screen> = window
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let (at, size) = (m.position(), m.size());
            (at.x, at.y, size.width, size.height)
        })
        .collect();
    // A screen that has since been unplugged must not take the window with it.
    let at = saved.filter(|at| reachable(*at, &screens)).or_else(|| {
        let area = *window.primary_monitor().ok()??.work_area();
        let size = window.outer_size().ok()?;
        Some((
            area.position.x + area.size.width as i32 - size.width as i32 - MARGIN,
            area.position.y + area.size.height as i32 - size.height as i32 - MARGIN,
        ))
    });
    if let Some((x, y)) = at {
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
}

/// Creates the window and shows it. Not for the main thread, except during setup.
fn open(app: &AppHandle) -> Result<(), String> {
    let _lifecycle = lock(&LIFECYCLE);
    if app.get_webview_window(LABEL).is_some() {
        return Ok(());
    }
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == LABEL)
        .ok_or_else(|| "The floating window is missing from the configuration".to_string())?;
    let failed = |error: tauri::Error| format!("Could not open the floating window: {error}");
    let window = WebviewWindowBuilder::from_config(app, config)
        .and_then(WebviewWindowBuilder::build)
        .map_err(failed)?;
    place(&window, prefs::get(app).float.at);
    window.show().map_err(failed)?;
    webviews::sync(app, LABEL);
    Ok(())
}

/// Opens it at startup if it was left on.
pub(crate) fn init(app: &AppHandle) {
    if prefs::get(app).float.on {
        if let Err(error) = open(app) {
            eprintln!("parallax-desktop: {error}");
        }
    }
}

pub(crate) fn moved(position: PhysicalPosition<i32>) {
    // Windows reports a minimized window far off every screen.
    if position.x > -30_000 {
        *lock(&MOVED) = Some((position.x, position.y));
    }
}

/// Writes down where it was put, if it was moved.
pub(crate) fn save_place(app: &AppHandle) {
    let moved = lock(&MOVED).take();
    if let Some(at) = moved {
        if let Err(error) = prefs::change(app, |p| p.float.at = Some(at)) {
            eprintln!("parallax-desktop: {error}");
        }
    }
}

fn set(app: &AppHandle, on: bool) -> Result<bool, String> {
    save_place(app);
    prefs::change(app, |p| p.float.on = on)?;
    if on {
        open(app)?;
    } else {
        let _lifecycle = lock(&LIFECYCLE);
        if let Some(window) = app.get_webview_window(LABEL) {
            window
                .destroy()
                .map_err(|error| format!("Could not close the floating window: {error}"))?;
        }
        webviews::sync(app, LABEL);
    }
    Ok(on)
}

/// Closing it with the keyboard is the same as its close button.
pub(crate) fn close_requested(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(error) = set(&app, false) {
            eprintln!("parallax-desktop: {error}");
        }
    });
}

#[tauri::command(async)]
pub fn float_get(app: AppHandle) -> bool {
    prefs::get(&app).float.on
}

#[tauri::command(async)]
pub fn float_set(app: AppHandle, on: bool) -> Result<bool, String> {
    set(&app, on)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_off_every_screen_is_not_used() {
        let screens = [(0, 0, 1920, 1080), (-1280, 0, 1280, 1024)];
        assert!(reachable((1600, 900), &screens));
        assert!(reachable((-1200, 10), &screens));
        assert!(!reachable((2500, 100), &screens));
        assert!(!reachable((0, -400), &screens));
        assert!(!reachable((100, 100), &[]));
    }
}

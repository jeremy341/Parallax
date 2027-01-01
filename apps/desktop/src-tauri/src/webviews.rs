//! The main and tray windows: when their webviews exist, and when they draw.
//!
//! A webview is several processes, so one is only kept while it is of use. The tray window is created at its
//! first click, and a window that stayed hidden for a while is closed and built again when asked for. A window
//! that is hidden or minimized is also told so, which stops its drawing and slows its timers; hiding the window
//! alone does not. The recording indicator is the recorder's own and is left as it is.
//!
//! Creating a window on the main thread from an event handler deadlocks on Windows, and whoever creates one
//! waits for the main thread. So apart from the first window, which is built during setup, everything here that
//! creates or shows one runs on another thread.

use std::sync::{mpsc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use tauri::utils::config::{WebviewUrl, WindowConfig};
use tauri::webview::PageLoadEvent;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::{bridge, floating, tray};

pub(crate) const TRAY_LABEL: &str = "tray";
pub(crate) const MAIN_LABEL: &str = "main";

/// A window that was hidden this long is closed. A short absence finds it exactly as it was.
const DISCARD_AFTER: Duration = Duration::from_secs(5 * 60);
/// A new window is shown once its page is there, or after this long whatever happened.
const LOAD_WAIT: Duration = Duration::from_secs(10);
const GONE_WAIT: Duration = Duration::from_secs(2);

/// Held while a window is created, shown or closed. Never taken on the main thread.
static LIFECYCLE: Mutex<()> = Mutex::new(());
static KEPT: Mutex<Kept> = Mutex::new(Kept {
    main: Pane::NEW,
    tray: Pane::NEW,
    main_place: None,
});

struct Kept {
    main: Pane,
    tray: Pane,
    /// Where the main window was when it was closed for having been hidden.
    main_place: Option<Place>,
}

impl Kept {
    fn pane(&mut self, label: &str) -> Option<&mut Pane> {
        match label {
            MAIN_LABEL => Some(&mut self.main),
            TRAY_LABEL => Some(&mut self.tray),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Pane {
    hidden_at: Option<Instant>,
    /// What the webview was last told. Nothing yet for a new one.
    drawn: Option<bool>,
}

impl Pane {
    const NEW: Self = Self {
        hidden_at: None,
        drawn: None,
    };
}

#[derive(Debug, Clone)]
struct Place {
    /// The page it showed, with its query.
    path: String,
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    maximized: bool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn is_long_hidden(hidden_at: Option<Instant>, now: Instant) -> bool {
    hidden_at.is_some_and(|at| now.duration_since(at) >= DISCARD_AFTER)
}

/// The address of a page inside the app, as a window's configuration takes it.
fn page_path(page: &str) -> String {
    page.trim_start_matches('/').to_string()
}

/// Brings the webview, the tracker poller and the idle clock in line with what the window now is. That happens
/// on the main thread, at once when called from it, so that two callers cannot apply their readings out of order.
pub(crate) fn sync(app: &AppHandle, label: &str) {
    let (handle, label) = (app.clone(), label.to_string());
    let _ = app.run_on_main_thread(move || sync_now(&handle, &label));
}

fn sync_now(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let visible = window.is_visible().unwrap_or(false);
        let drawn = visible && !window.is_minimized().unwrap_or(false);
        let changed = lock(&KEPT).pane(label).is_some_and(|pane| {
            // A minimized window stays: closing it would take it off the taskbar.
            if visible {
                pane.hidden_at = None;
            } else {
                pane.hidden_at.get_or_insert_with(Instant::now);
            }
            pane.drawn.replace(drawn) != Some(drawn)
        });
        if changed {
            let webview: &tauri::Webview = window.as_ref();
            let _ = if drawn {
                webview.show()
            } else {
                webview.hide()
            };
        }
    }
    // The floating window shows today's time, so it counts for how often the tracker is asked.
    let visible = [TRAY_LABEL, MAIN_LABEL, floating::LABEL].into_iter().any(|label| {
        app.get_webview_window(label)
            .map(|window| {
                window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false)
            })
            .unwrap_or(false)
    });
    bridge::set_tray_visible(visible);
}

pub(crate) fn hide(app: &AppHandle, label: &str) -> Result<(), String> {
    let window = app
        .get_webview_window(label)
        .ok_or_else(|| "That window is not open".to_string())?;
    window
        .hide()
        .map_err(|error| format!("Could not hide the window: {error}"))?;
    sync(app, label);
    Ok(())
}

fn config_for(app: &AppHandle, label: &str) -> Result<WindowConfig, String> {
    app.config()
        .app
        .windows
        .iter()
        .find(|window| window.label == label)
        .cloned()
        .ok_or_else(|| format!("The {label} window is missing from the Tauri configuration"))
}

fn build(app: &AppHandle, config: &WindowConfig) -> Result<WebviewWindow, String> {
    WebviewWindowBuilder::from_config(app, config)
        .and_then(WebviewWindowBuilder::build)
        .map_err(|error| format!("Could not create the {} window: {error}", config.label))
}

/// Builds a hidden window and waits for its page, so it does not appear empty. Not for the main thread.
fn build_loaded(app: &AppHandle, mut config: WindowConfig) -> Result<WebviewWindow, String> {
    config.visible = false;
    let (loaded, wait) = mpsc::channel();
    let window = WebviewWindowBuilder::from_config(app, &config)
        .map(|builder| {
            builder.on_page_load(move |_, page| {
                if page.event() == PageLoadEvent::Finished {
                    let _ = loaded.send(());
                }
            })
        })
        .and_then(WebviewWindowBuilder::build)
        .map_err(|error| format!("Could not create the {} window: {error}", config.label))?;
    let _ = wait.recv_timeout(LOAD_WAIT);
    Ok(window)
}

fn focus(window: &WebviewWindow) -> Result<(), String> {
    window
        .show()
        .map_err(|error| format!("Could not show the window: {error}"))?;
    // A hidden webview cannot take the keyboard focus, so it is shown first.
    sync(window.app_handle(), window.label());
    window
        .set_focus()
        .map_err(|error| format!("Could not focus the window: {error}"))
}

/// The first window, during setup, before anything else can ask for one.
pub(crate) fn open_first(app: &AppHandle) -> Result<(), String> {
    focus(&build(app, &config_for(app, MAIN_LABEL)?)?)
}

/// Shows the main window, on `page` if one is named. Not for the main thread.
pub(crate) fn open_main(app: &AppHandle, page: Option<&str>) -> Result<(), String> {
    let _lifecycle = lock(&LIFECYCLE);
    match app.get_webview_window(MAIN_LABEL) {
        Some(window) => {
            if window.is_minimized().unwrap_or(false) {
                window
                    .unminimize()
                    .map_err(|error| format!("Could not restore the main window: {error}"))?;
            }
            focus(&window)?;
            if let Some(page) = page {
                app.emit("app://navigate", serde_json::json!({ "page": page }))
                    .map_err(|error| format!("Could not navigate the main window: {error}"))?;
            }
        }
        // A new window starts on the page: nobody is listening for a message yet.
        None => {
            let place = lock(&KEPT).main_place.clone();
            let mut config = config_for(app, MAIN_LABEL)?;
            let path = page
                .map(page_path)
                .or_else(|| place.as_ref().map(|place| place.path.clone()));
            if let Some(path) = path {
                config.url = WebviewUrl::App(path.into());
            }
            let window = build_loaded(app, config)?;
            if let Some(place) = place {
                put_back(&window, &place);
            }
            focus(&window)?;
        }
    }

    if app
        .get_webview_window(TRAY_LABEL)
        .is_some_and(|tray| tray.is_visible().unwrap_or(false))
    {
        let _ = hide(app, TRAY_LABEL);
    }
    Ok(())
}

/// Shows the tray window where `place` puts it. Not for the main thread.
pub(crate) fn open_tray(
    app: &AppHandle,
    place: impl FnOnce(&WebviewWindow) -> Result<(), String>,
) -> Result<(), String> {
    let _lifecycle = lock(&LIFECYCLE);
    let window = match app.get_webview_window(TRAY_LABEL) {
        Some(window) => window,
        None => build_loaded(app, config_for(app, TRAY_LABEL)?)?,
    };
    place(&window)?;
    focus(&window)
}

fn put_back(window: &WebviewWindow, place: &Place) {
    // A screen that has since been unplugged must not take the window with it.
    let on_a_screen = window.available_monitors().is_ok_and(|monitors| {
        monitors.iter().any(|monitor| {
            let (from, size) = (monitor.position(), monitor.size());
            let (x, y) = (place.position.x + 100, place.position.y + 20);
            x >= from.x
                && y >= from.y
                && x < from.x + size.width as i32
                && y < from.y + size.height as i32
        })
    });
    if !on_a_screen {
        return;
    }
    let _ = window.set_position(place.position);
    if place.maximized {
        let _ = window.maximize();
    } else {
        let _ = window.set_size(place.size);
    }
}

fn place_of(window: &WebviewWindow) -> Option<Place> {
    let url = window.url().ok()?;
    let mut path = page_path(url.path());
    if let Some(query) = url.query() {
        path = format!("{path}?{query}");
    }
    Some(Place {
        path,
        position: window.outer_position().ok()?,
        size: window.inner_size().ok()?,
        maximized: window.is_maximized().unwrap_or(false),
    })
}

/// A destroyed window is still handed out until the main thread has seen to it.
fn wait_until_gone(app: &AppHandle, label: &str) {
    let until = Instant::now() + GONE_WAIT;
    while app.get_webview_window(label).is_some() && Instant::now() < until {
        thread::sleep(Duration::from_millis(10));
    }
}

/// Whether the app window or the tray window is on screen or in the taskbar.
pub(crate) fn any_in_use(app: &AppHandle) -> bool {
    [MAIN_LABEL, TRAY_LABEL].into_iter().any(|label| {
        app.get_webview_window(label)
            .is_some_and(|window| window.is_visible().unwrap_or(true))
    })
}

/// Closes the windows that have been hidden for long. With none left the webview's processes end too.
/// The tracker poller calls this, so that it needs no timer of its own.
pub(crate) fn discard_idle(app: &AppHandle) {
    let now = Instant::now();
    let idle = {
        let kept = lock(&KEPT);
        [
            (MAIN_LABEL, is_long_hidden(kept.main.hidden_at, now)),
            (TRAY_LABEL, is_long_hidden(kept.tray.hidden_at, now)),
        ]
    };
    for (label, idle) in idle {
        if !idle {
            continue;
        }
        let _lifecycle = lock(&LIFECYCLE);
        let Some(window) = app.get_webview_window(label) else {
            continue;
        };
        if window.is_visible().unwrap_or(true) {
            continue;
        }
        let place = (label == MAIN_LABEL).then(|| place_of(&window)).flatten();
        if window.destroy().is_ok() {
            wait_until_gone(app, label);
            if label == TRAY_LABEL {
                tray::page_closed();
            }
            let mut kept = lock(&KEPT);
            if let Some(pane) = kept.pane(label) {
                *pane = Pane::NEW;
            }
            if place.is_some() {
                kept.main_place = place;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_window_hidden_for_long_is_closed() {
        let now = Instant::now();
        assert!(!is_long_hidden(None, now));
        assert!(!is_long_hidden(Some(now), now));
        assert!(!is_long_hidden(
            Some(now),
            now + DISCARD_AFTER - Duration::from_secs(1)
        ));
        assert!(is_long_hidden(Some(now), now + DISCARD_AFTER));
    }

    #[test]
    fn a_page_name_becomes_an_address_inside_the_app() {
        assert_eq!(page_path("/today"), "today");
        assert_eq!(page_path("settings?tab=account"), "settings?tab=account");
    }
}

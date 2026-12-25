//! The tray icon, its menu and the small status window beside it.

use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use chrono::{DateTime, Local, Utc};
use serde::Serialize;
use tauri::image::Image;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Listener, Manager, PhysicalPosition, WebviewWindow, Window, Wry};

use crate::bridge::{self, DaemonStatus};
use crate::recorder::{self, Light};
use crate::webviews::{self, TRAY_LABEL};

const ACTION_ERROR_EVENT: &str = "app://action-error";
const POPUP_MARGIN: i32 = 8;
/// A click on the tray icon first takes focus from the tray window, which hides it. A click that
/// arrives within this long of that must not open it again.
const BLUR_CLICK_WINDOW: Duration = Duration::from_millis(300);

static BLUR_HIDDEN_AT: Mutex<Option<Instant>> = Mutex::new(None);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PopupPoint {
    x: i32,
    y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PopupWorkArea {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PopupSize {
    width: u32,
    height: u32,
}

/// What the tray menu shows: one line of status and which commands make sense right now.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MenuState {
    label: String,
    pause: bool,
    resume: bool,
    turn_off: bool,
    turn_on: bool,
}

#[derive(Debug, Clone, Copy)]
enum MenuAction {
    Open,
    Pause(&'static str),
    Resume,
    Tracking(bool),
    Recorder(fn(&AppHandle) -> recorder::Status),
    Quit,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActionError {
    title: &'static str,
    message: String,
}

/// The tray page as far as failures go: whether it hears events yet, and what it has still to be told.
struct TrayPage {
    listening: bool,
    unseen: Option<ActionError>,
}

impl TrayPage {
    const CLOSED: Self = Self {
        listening: false,
        unseen: None,
    };

    /// Keeps a failure for a page that does not listen yet. Gives it back when an event will reach the page.
    fn tell(&mut self, error: ActionError) -> Option<ActionError> {
        if self.listening {
            return Some(error);
        }
        self.unseen = Some(error);
        None
    }

    /// The page asks this once it listens.
    fn heard(&mut self) -> Option<ActionError> {
        self.listening = true;
        self.unseen.take()
    }
}

static TRAY_PAGE: Mutex<TrayPage> = Mutex::new(TrayPage::CLOSED);

fn tray_page() -> MutexGuard<'static, TrayPage> {
    TRAY_PAGE.lock().unwrap_or_else(PoisonError::into_inner)
}

#[tauri::command]
pub fn take_action_error() -> Option<ActionError> {
    tray_page().heard()
}

/// The tray window was closed, so the next failure waits for its next page.
pub(crate) fn page_closed() {
    tray_page().listening = false;
}

struct MenuItems {
    status: MenuItem<Wry>,
    pause: [MenuItem<Wry>; 3],
    resume: MenuItem<Wry>,
    turn_off: MenuItem<Wry>,
    turn_on: MenuItem<Wry>,
    recording: MenuItem<Wry>,
    save_recording: MenuItem<Wry>,
    pause_recording: MenuItem<Wry>,
    resume_recording: MenuItem<Wry>,
    stop_recording: MenuItem<Wry>,
}

/// The icon with nothing on it, with a red dot while recording, and with an amber one while that is paused.
struct Icons {
    plain: Image<'static>,
    red: Image<'static>,
    amber: Image<'static>,
}

struct Tray {
    icon: TrayIcon,
    items: MenuItems,
    icons: Icons,
    /// The latest word on tracking and on recording. The tooltip says both.
    shown: Mutex<(String, Light)>,
}

fn recording_label(light: Light) -> Option<&'static str> {
    match light {
        Light::Off => None,
        Light::On => Some("Recording the screen"),
        Light::Keeping => Some("Recording and keeping the screen"),
        Light::Waiting => Some("Recording, no picture right now"),
        Light::Paused => Some("Recording paused"),
        Light::Ended => Some("Recording ended by itself"),
    }
}

/// The recording line of the menu. While capture is off there is room to say what is about to be deleted.
fn recording_line(light: Light, expiring: u32) -> String {
    match (recording_label(light), expiring) {
        (Some(label), _) => label.to_string(),
        (None, 0) => "Not recording the screen".to_string(),
        (None, 1) => "A kept session is deleted within a day".to_string(),
        (None, n) => format!("{n} kept sessions are deleted within a day"),
    }
}

/// A copy of the icon with a dot in its lower right corner, large enough to survive scaling to 16 px.
fn with_dot(icon: &Image, colour: [u8; 3]) -> Image<'static> {
    let (width, height) = (icon.width(), icon.height());
    let mut rgba = icon.rgba().to_vec();
    let edge = f64::from(width.min(height));
    let (outer, inner) = (edge * 0.32, edge * 0.26);
    let centre = (f64::from(width) - outer, f64::from(height) - outer);
    for (i, pixel) in (0u32..).zip(rgba.chunks_exact_mut(4)) {
        let (x, y) = (f64::from(i % width) + 0.5, f64::from(i / width) + 0.5);
        let distance = (x - centre.0).hypot(y - centre.1);
        if distance <= inner {
            pixel.copy_from_slice(&[colour[0], colour[1], colour[2], 255]);
        } else if distance <= outer {
            pixel.copy_from_slice(&[255; 4]);
        }
    }
    Image::new_owned(rgba, width, height)
}

fn paused_label(until: f64, now: DateTime<Local>) -> String {
    let Some(until) = DateTime::<Utc>::from_timestamp(until as i64, 0) else {
        return "Paused".to_string();
    };
    let until = until.with_timezone(&Local);
    let day = if until.date_naive() == now.date_naive() {
        ""
    } else {
        "tomorrow "
    };
    format!("Paused until {day}{}", until.format("%H:%M"))
}

/// Same order of precedence as the tracker's own menu, so the two never disagree.
fn status_label(status: &DaemonStatus, now: DateTime<Local>) -> String {
    let text = if status.problem.is_some() {
        "Cannot read the tracker"
    } else if !status.reachable {
        if status.installed {
            "Tracker not running"
        } else {
            "Tracker not installed"
        }
    } else if status.update_required {
        "Update required"
    } else if status.tracking_off {
        "Tracking off"
    } else if let Some(until) = status.paused_until {
        return paused_label(until, now);
    } else if status.tracking_error {
        "Tracking problem"
    } else if status.local_only {
        "Tracking locally"
    } else if status.token_rejected {
        "Sign-in rejected"
    } else if status.username.is_none() {
        "Not signed in"
    } else if status.upload_error.is_some() {
        "Tracking, upload failing"
    } else {
        "Tracking"
    };
    text.to_string()
}

fn menu_state(status: &DaemonStatus, now: DateTime<Local>) -> MenuState {
    let controllable = status.reachable && status.problem.is_none();
    let on = controllable && !status.tracking_off;
    let paused = status.paused_until.is_some();
    MenuState {
        label: status_label(status, now),
        pause: on && !paused,
        resume: on && paused,
        turn_off: on,
        turn_on: controllable && status.tracking_off,
    }
}

fn menu_action(id: &str) -> Option<MenuAction> {
    Some(match id {
        "open" => MenuAction::Open,
        "pause:half_hour" => MenuAction::Pause("half_hour"),
        "pause:hour" => MenuAction::Pause("hour"),
        "pause:tomorrow" => MenuAction::Pause("tomorrow"),
        "resume" => MenuAction::Resume,
        "tracking:off" => MenuAction::Tracking(false),
        "tracking:on" => MenuAction::Tracking(true),
        "recording:save" => MenuAction::Recorder(recorder::save),
        "recording:pause" => MenuAction::Recorder(recorder::pause),
        "recording:resume" => MenuAction::Recorder(recorder::resume),
        "recording:stop" => MenuAction::Recorder(recorder::stop),
        "quit" => MenuAction::Quit,
        _ => return None,
    })
}

fn popup_position(
    anchor: PopupPoint,
    popup: PopupSize,
    area: PopupWorkArea,
    margin: i32,
) -> PopupPoint {
    let left = i64::from(area.x);
    let top = i64::from(area.y);
    let right = left + i64::from(area.width);
    let bottom = top + i64::from(area.height);
    let popup_width = i64::from(popup.width);
    let popup_height = i64::from(popup.height);
    let margin = i64::from(margin.max(0));

    let max_x = (right - popup_width).max(left);
    let x = (i64::from(anchor.x) - popup_width / 2).clamp(left, max_x);

    let below = i64::from(anchor.y) + margin;
    let above = i64::from(anchor.y) - popup_height - margin;
    let candidate_y = if below + popup_height <= bottom {
        below
    } else {
        above
    };
    let max_y = (bottom - popup_height).max(top);
    let y = candidate_y.clamp(top, max_y);

    PopupPoint {
        x: i32::try_from(x).unwrap_or(area.x),
        y: i32::try_from(y).unwrap_or(area.y),
    }
}

fn point_from_physical(x: f64, y: f64) -> PopupPoint {
    fn coordinate(value: f64) -> i32 {
        if !value.is_finite() {
            return 0;
        }
        value
            .round()
            .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
    }

    PopupPoint {
        x: coordinate(x),
        y: coordinate(y),
    }
}

/// Puts the tray window beside `position`.
fn place_tray_window(window: &WebviewWindow, position: PopupPoint) -> Result<(), String> {
    let app = window.app_handle();
    let size = window
        .outer_size()
        .map_err(|error| format!("Could not read the tray window size: {error}"))?;
    let monitor = app
        .monitor_from_point(f64::from(position.x), f64::from(position.y))
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten())
        .ok_or_else(|| "Could not find a display for the tray window".to_string())?;
    let area = monitor.work_area();
    let point = popup_position(
        position,
        PopupSize {
            width: size.width,
            height: size.height,
        },
        PopupWorkArea {
            x: area.position.x,
            y: area.position.y,
            width: area.size.width,
            height: area.size.height,
        },
        POPUP_MARGIN,
    );

    window
        .set_position(PhysicalPosition::new(point.x, point.y))
        .map_err(|error| format!("Could not position the tray window: {error}"))
}

fn show_tray_window(app: &AppHandle, position: PopupPoint) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let shown = webviews::open_tray(&app, |window| place_tray_window(window, position));
        if let Err(error) = shown {
            eprintln!("parallax-desktop: {error}");
        }
    });
}

fn click_opens(visible: bool, since_blur_hide: Option<Duration>) -> bool {
    !visible && !matches!(since_blur_hide, Some(age) if age < BLUR_CLICK_WINDOW)
}

/// The tray window goes away when the user clicks elsewhere.
pub(crate) fn hide_on_blur(window: &Window) {
    if !window.is_visible().unwrap_or(false) {
        return;
    }
    if let Ok(mut hidden_at) = BLUR_HIDDEN_AT.lock() {
        *hidden_at = Some(Instant::now());
    }
    let _ = webviews::hide(window.app_handle(), TRAY_LABEL);
}

fn toggle_tray_window(app: &AppHandle, position: PopupPoint) {
    let visible = app
        .get_webview_window(TRAY_LABEL)
        .is_some_and(|window| window.is_visible().unwrap_or(false));
    let since_blur_hide = BLUR_HIDDEN_AT
        .lock()
        .ok()
        .and_then(|hidden_at| hidden_at.map(|at| at.elapsed()));
    if click_opens(visible, since_blur_hide) {
        show_tray_window(app, position);
    } else if visible {
        let _ = webviews::hide(app, TRAY_LABEL);
    }
}

/// A menu has nowhere to put an error, so the tray window opens and says what failed.
fn report_failure(app: &AppHandle, title: &'static str, message: String) {
    eprintln!("parallax-desktop: {title}: {message}");
    // Taken out first, so that the lock is not held while the event is sent.
    let heard = tray_page().tell(ActionError { title, message });
    if let Some(error) = heard {
        let _ = app.emit(ACTION_ERROR_EVENT, error);
    }
    let anchor = app
        .cursor_position()
        .map(|cursor| point_from_physical(cursor.x, cursor.y))
        .unwrap_or(PopupPoint { x: 0, y: 0 });
    show_tray_window(app, anchor);
}

fn run_daemon_action(
    app: &AppHandle,
    title: &'static str,
    action: impl Future<Output = Result<DaemonStatus, String>> + Send + 'static,
) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(message) = action.await {
            report_failure(&app, title, message);
        }
    });
}

fn handle_menu(app: &AppHandle, event: MenuEvent) {
    match menu_action(event.id().as_ref()) {
        Some(MenuAction::Open) => {
            let app = app.clone();
            tauri::async_runtime::spawn_blocking(move || {
                if let Err(message) = webviews::open_main(&app, None) {
                    report_failure(&app, "Could not open Parallax", message);
                }
            });
        }
        Some(MenuAction::Pause(duration)) => run_daemon_action(
            app,
            "Could not pause tracking",
            bridge::daemon_pause(duration.to_string()),
        ),
        Some(MenuAction::Resume) => {
            run_daemon_action(app, "Could not resume tracking", bridge::daemon_resume())
        }
        Some(MenuAction::Tracking(on)) => run_daemon_action(
            app,
            if on {
                "Could not turn tracking on"
            } else {
                "Could not turn tracking off"
            },
            bridge::daemon_set_tracking(on),
        ),
        // Telling the windows about the change waits for this thread, so it cannot happen on it.
        Some(MenuAction::Recorder(action)) => {
            let app = app.clone();
            tauri::async_runtime::spawn_blocking(move || action(&app));
        }
        Some(MenuAction::Quit) => app.exit(0),
        None => {}
    }
}

fn show_tooltip(tray: &Tray, change: impl FnOnce(&mut (String, Light))) {
    let text = {
        let mut shown = tray.shown.lock().unwrap_or_else(|e| e.into_inner());
        change(&mut shown);
        match recording_label(shown.1) {
            Some(recording) => format!("Parallax — {recording}. {}", shown.0),
            None => format!("Parallax — {}", shown.0),
        }
    };
    let _ = tray.icon.set_tooltip(Some(text));
}

fn apply_recording(tray: &Tray, status: &recorder::Status) {
    let items = &tray.items;
    let light = status.light();
    let line = recording_line(light, status.expiring());
    let _ = items.recording.set_text(line);
    let _ = items.save_recording.set_enabled(status.can_save());
    let running = matches!(light, Light::On | Light::Keeping | Light::Waiting);
    let _ = items.pause_recording.set_enabled(running);
    let _ = items.resume_recording.set_enabled(light == Light::Paused);
    let _ = items
        .stop_recording
        .set_enabled(running || light == Light::Paused);
    let icon = match light {
        Light::On | Light::Keeping | Light::Waiting => &tray.icons.red,
        Light::Paused | Light::Ended => &tray.icons.amber,
        Light::Off => &tray.icons.plain,
    };
    let _ = tray.icon.set_icon(Some(icon.clone()));
    show_tooltip(tray, |shown| shown.1 = light);
}

fn apply_menu_state(tray: &Tray, state: &MenuState) {
    let items = &tray.items;
    let _ = items.status.set_text(format!("Status: {}", state.label));
    show_tooltip(tray, |shown| shown.0.clone_from(&state.label));
    for item in &items.pause {
        let _ = item.set_enabled(state.pause);
    }
    let _ = items.resume.set_enabled(state.resume);
    let _ = items.turn_off.set_enabled(state.turn_off);
    let _ = items.turn_on.set_enabled(state.turn_on);
}

pub(crate) fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let item = |id: &str, text: &str, enabled: bool| {
        MenuItem::with_id(app, id, text, enabled, None::<&str>)
    };
    let items = MenuItems {
        status: item("status", "Status: checking…", false)?,
        pause: [
            item("pause:half_hour", "Pause tracking 30 min", false)?,
            item("pause:hour", "Pause tracking 1 hour", false)?,
            item("pause:tomorrow", "Pause tracking until tomorrow", false)?,
        ],
        resume: item("resume", "Resume tracking", false)?,
        turn_off: item("tracking:off", "Turn tracking off", false)?,
        turn_on: item("tracking:on", "Turn tracking on", false)?,
        recording: item("recording", "Not recording the screen", false)?,
        save_recording: item("recording:save", "Save the last minutes", false)?,
        pause_recording: item("recording:pause", "Pause recording", false)?,
        resume_recording: item("recording:resume", "Resume recording", false)?,
        stop_recording: item("recording:stop", "Turn recording off", false)?,
    };
    let open = item("open", "Open Parallax", true)?;
    let quit = item("quit", "Quit", true)?;
    let separators = [
        PredefinedMenuItem::separator(app)?,
        PredefinedMenuItem::separator(app)?,
        PredefinedMenuItem::separator(app)?,
        PredefinedMenuItem::separator(app)?,
    ];
    let menu = Menu::with_items(
        app,
        &[
            &items.status,
            &separators[0],
            &open,
            &items.pause[0],
            &items.pause[1],
            &items.pause[2],
            &items.resume,
            &separators[1],
            &items.turn_off,
            &items.turn_on,
            &separators[2],
            &items.recording,
            &items.save_recording,
            &items.pause_recording,
            &items.resume_recording,
            &items.stop_recording,
            &separators[3],
            &quit,
        ],
    )?;
    let plain = Image::from_bytes(include_bytes!("../icons/icon.png"))?;
    let icons = Icons {
        red: with_dot(&plain, [214, 40, 40]),
        amber: with_dot(&plain, [224, 160, 67]),
        plain,
    };
    let app_for_click = app.clone();
    let icon = TrayIconBuilder::with_id("parallax")
        .icon(icons.plain.clone())
        .tooltip("Parallax — checking status")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(handle_menu)
        .on_tray_icon_event(move |_icon, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                position,
                ..
            } = event
            {
                toggle_tray_window(&app_for_click, point_from_physical(position.x, position.y));
            }
        })
        .build(app)?;

    let tray = Arc::new(Tray {
        icon,
        items,
        icons,
        shown: Mutex::new(("checking status".to_string(), Light::Off)),
    });
    let tray_for_recording = tray.clone();
    app.listen(recorder::STATUS_EVENT, move |event| {
        if let Ok(status) = serde_json::from_str::<recorder::Status>(event.payload()) {
            apply_recording(&tray_for_recording, &status);
        }
    });
    app.listen("daemon://status", move |event| {
        if let Ok(status) = serde_json::from_str::<DaemonStatus>(event.payload()) {
            apply_menu_state(&tray, &menu_state(&status, Local::now()));
        }
    });

    Ok(())
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    fn tracking() -> DaemonStatus {
        DaemonStatus {
            reachable: true,
            installed: true,
            username: Some("sample".to_string()),
            ..DaemonStatus::default()
        }
    }

    fn noon() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap()
    }

    fn label(change: impl FnOnce(&mut DaemonStatus)) -> String {
        let mut status = tracking();
        change(&mut status);
        status_label(&status, noon())
    }

    #[test]
    fn the_status_line_names_every_tracker_state() {
        assert_eq!(label(|_| {}), "Tracking");
        assert_eq!(label(|s| s.local_only = true), "Tracking locally");
        assert_eq!(label(|s| s.tracking_off = true), "Tracking off");
        assert_eq!(label(|s| s.username = None), "Not signed in");
        assert_eq!(label(|s| s.token_rejected = true), "Sign-in rejected");
        assert_eq!(label(|s| s.update_required = true), "Update required");
        assert_eq!(label(|s| s.tracking_error = true), "Tracking problem");
        assert_eq!(
            label(|s| s.upload_error = Some("timeout".to_string())),
            "Tracking, upload failing"
        );
        assert_eq!(label(|s| s.reachable = false), "Tracker not running");
        assert_eq!(
            label(|s| {
                s.reachable = false;
                s.installed = false;
            }),
            "Tracker not installed"
        );
        assert_eq!(
            label(|s| {
                s.reachable = false;
                s.problem = Some("refused".to_string());
            }),
            "Cannot read the tracker"
        );
    }

    /// The tracker sends fractional seconds; an integer-only reading never showed a pause.
    #[test]
    fn a_pause_is_read_from_the_payload_the_poller_sends() {
        let mut status = tracking();
        status.paused_until = Some(noon().timestamp() as f64 + 1800.5);
        let payload = serde_json::to_string(&status).unwrap();

        let state = menu_state(&serde_json::from_str(&payload).unwrap(), noon());

        assert_eq!(state.label, "Paused until 12:30");
        assert!(state.resume);
        assert!(!state.pause);
    }

    #[test]
    fn a_pause_that_ends_on_another_day_says_so() {
        let midnight = Local.with_ymd_and_hms(2026, 6, 2, 0, 0, 0).unwrap();
        assert_eq!(
            paused_label(midnight.timestamp() as f64, noon()),
            "Paused until tomorrow 00:00"
        );
    }

    #[test]
    fn commands_are_only_offered_when_the_tracker_can_take_them() {
        let on = menu_state(&tracking(), noon());
        assert!(on.pause && on.turn_off);
        assert!(!on.resume && !on.turn_on);

        let mut off = tracking();
        off.tracking_off = true;
        let off = menu_state(&off, noon());
        assert!(off.turn_on);
        assert!(!off.pause && !off.resume && !off.turn_off);

        let down = menu_state(&DaemonStatus::unavailable(true), noon());
        assert!(!down.pause && !down.resume && !down.turn_off && !down.turn_on);
    }

    #[test]
    fn menu_ids_map_to_commands() {
        assert!(matches!(
            menu_action("pause:hour"),
            Some(MenuAction::Pause("hour"))
        ));
        assert!(matches!(
            menu_action("tracking:off"),
            Some(MenuAction::Tracking(false))
        ));
        assert!(matches!(
            menu_action("recording:stop"),
            Some(MenuAction::Recorder(_))
        ));
        assert!(matches!(
            menu_action("recording:save"),
            Some(MenuAction::Recorder(_))
        ));
        assert!(matches!(menu_action("quit"), Some(MenuAction::Quit)));
        assert!(menu_action("status").is_none());
        assert!(menu_action("recording").is_none());
    }

    #[test]
    fn only_an_idle_recorder_is_left_out_of_the_tooltip() {
        assert_eq!(recording_label(Light::Off), None);
        for light in [
            Light::On,
            Light::Keeping,
            Light::Waiting,
            Light::Paused,
            Light::Ended,
        ] {
            assert!(recording_label(light).unwrap().starts_with("Recording"));
        }
    }

    #[test]
    fn the_menu_says_when_kept_sessions_are_about_to_go() {
        assert_eq!(recording_line(Light::Off, 0), "Not recording the screen");
        assert!(recording_line(Light::Off, 1).starts_with("A kept session"));
        assert!(recording_line(Light::Off, 3).starts_with("3 kept sessions"));
        assert_eq!(recording_line(Light::On, 3), "Recording the screen");
    }

    #[test]
    fn the_recording_dot_covers_the_corner_and_leaves_the_rest() {
        let plain = Image::new_owned(vec![9; 32 * 32 * 4], 32, 32);
        let marked = with_dot(&plain, [214, 40, 40]);
        let at = |x: usize, y: usize| &marked.rgba()[(y * 32 + x) * 4..][..4];
        assert_eq!(at(22, 22), [214, 40, 40, 255]);
        assert_eq!(at(4, 4), [9; 4]);
    }

    #[test]
    fn the_click_that_blurred_the_window_does_not_reopen_it() {
        assert!(click_opens(false, None));
        assert!(click_opens(false, Some(Duration::from_secs(1))));
        assert!(!click_opens(false, Some(Duration::from_millis(50))));
        assert!(!click_opens(true, None));
    }

    #[test]
    fn a_failure_waits_until_the_tray_page_listens() {
        let failure = || ActionError {
            title: "Could not pause tracking",
            message: "no answer".to_string(),
        };
        let mut page = TrayPage::CLOSED;
        assert!(page.tell(failure()).is_none());
        assert!(page.heard().is_some());
        assert!(page.heard().is_none());
        assert!(page.tell(failure()).is_some());
    }

    #[test]
    fn popup_is_clamped_inside_the_selected_monitor_work_area() {
        assert_eq!(
            popup_position(
                PopupPoint { x: 985, y: 975 },
                PopupSize {
                    width: 360,
                    height: 460,
                },
                PopupWorkArea {
                    x: 0,
                    y: 0,
                    width: 1000,
                    height: 1000,
                },
                POPUP_MARGIN,
            ),
            PopupPoint { x: 640, y: 507 }
        );
    }

    #[test]
    fn popup_position_supports_monitors_left_of_the_primary_display() {
        assert_eq!(
            popup_position(
                PopupPoint { x: -1500, y: 800 },
                PopupSize {
                    width: 360,
                    height: 460,
                },
                PopupWorkArea {
                    x: -1920,
                    y: 0,
                    width: 1920,
                    height: 1080,
                },
                POPUP_MARGIN,
            ),
            PopupPoint { x: -1680, y: 332 }
        );
    }
}

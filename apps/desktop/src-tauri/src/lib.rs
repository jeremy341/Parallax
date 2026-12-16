mod bridge;

use chrono::{DateTime, Local, Utc};
use serde::Serialize;
use serde_json::Value;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Listener, Manager, PhysicalPosition, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};
use tauri_plugin_autostart::ManagerExt as _;
use url::Url;

const TRAY_LABEL: &str = "tray";
const MAIN_LABEL: &str = "main";
const PAUSE_IDS: [&str; 3] = ["pause:half_hour", "pause:hour", "pause:tomorrow"];
const EXTERNAL_HTTPS_HOSTS: &[&str] = &["parallax.dino.icu"];
const POPUP_MARGIN: i32 = 8;

#[derive(Debug, Serialize)]
struct AppInfo {
    app_version: String,
    os: String,
    arch: String,
    autostart: bool,
    install_dir: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrayStatus {
    NotReachable,
    PausedUntil(i64),
    TrackingOff,
    Tracking,
}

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

fn status_from_payload(payload: &Value) -> TrayStatus {
    if !payload
        .get("reachable")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return TrayStatus::NotReachable;
    }

    if let Some(until) = payload.get("paused_until").and_then(Value::as_i64) {
        return TrayStatus::PausedUntil(until);
    }

    if payload
        .get("tracking_off")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return TrayStatus::TrackingOff;
    }

    TrayStatus::Tracking
}

fn status_text(status: &TrayStatus) -> String {
    match status {
        TrayStatus::NotReachable => "Not reachable".to_string(),
        TrayStatus::PausedUntil(unix_seconds) => {
            let time = DateTime::<Utc>::from_timestamp(*unix_seconds, 0)
                .map(|utc| utc.with_timezone(&Local).format("%H:%M").to_string())
                .unwrap_or_else(|| "unknown time".to_string());
            format!("Paused until {time}")
        }
        TrayStatus::TrackingOff => "Tracking off".to_string(),
        TrayStatus::Tracking => "Tracking".to_string(),
    }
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

fn validate_external_url(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|_| "The link is not a valid URL".to_string())?;
    let allowed_host = url
        .host_str()
        .is_some_and(|host| EXTERNAL_HTTPS_HOSTS.contains(&host));
    let no_credentials = url.username().is_empty() && url.password().is_none();
    let standard_https_port = url.port_or_known_default() == Some(443);

    if url.scheme() != "https" || !allowed_host || !no_credentials || !standard_https_port {
        return Err("Only approved Parallax HTTPS links can be opened".to_string());
    }

    Ok(url)
}

fn app_info_for(app: &AppHandle) -> Result<AppInfo, String> {
    #[cfg(target_os = "windows")]
    let os = "windows";
    #[cfg(target_os = "macos")]
    let os = "macos";
    #[cfg(target_os = "linux")]
    let os = "linux";

    let install_dir = std::env::current_exe().ok().and_then(|path| {
        path.parent()
            .map(|parent| parent.to_string_lossy().into_owned())
    });

    Ok(AppInfo {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        os: os.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        autostart: app
            .autolaunch()
            .is_enabled()
            .map_err(|_| "Could not read the start-at-login setting".to_string())?,
        install_dir,
    })
}

fn ensure_main_window(app: &AppHandle) -> Result<WebviewWindow, String> {
    if let Some(window) = app.get_webview_window(MAIN_LABEL) {
        return Ok(window);
    }

    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == MAIN_LABEL)
        .ok_or_else(|| "The main window is missing from the Tauri configuration".to_string())?;

    WebviewWindowBuilder::from_config(app, config)
        .map_err(|error| format!("Could not prepare the main window: {error}"))?
        .build()
        .map_err(|error| format!("Could not create the main window: {error}"))
}

fn set_poll_visibility(app: &AppHandle) {
    let visible = [TRAY_LABEL, MAIN_LABEL].into_iter().any(|label| {
        app.get_webview_window(label)
            .map(|window| {
                window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false)
            })
            .unwrap_or(false)
    });
    bridge::set_tray_visible(visible);
}

fn hide_window(window: &WebviewWindow) -> Result<(), String> {
    window
        .hide()
        .map_err(|error| format!("Could not hide the window: {error}"))?;
    set_poll_visibility(window.app_handle());
    Ok(())
}

fn show_main_window(app: &AppHandle, page: Option<&str>) -> Result<(), String> {
    let window = ensure_main_window(app)?;
    if window.is_minimized().unwrap_or(false) {
        window
            .unminimize()
            .map_err(|error| format!("Could not restore the main window: {error}"))?;
    }
    window
        .show()
        .map_err(|error| format!("Could not show the main window: {error}"))?;
    window
        .set_focus()
        .map_err(|error| format!("Could not focus the main window: {error}"))?;

    if let Some(page) = page {
        app.emit("app://navigate", serde_json::json!({ "page": page }))
            .map_err(|error| format!("Could not navigate the main window: {error}"))?;
    }

    if let Some(tray) = app.get_webview_window(TRAY_LABEL) {
        if tray.is_visible().unwrap_or(false) {
            let _ = tray.hide();
        }
    }
    set_poll_visibility(app);
    Ok(())
}

fn show_tray_window(app: &AppHandle, position: PopupPoint) -> Result<(), String> {
    let window = app
        .get_webview_window(TRAY_LABEL)
        .ok_or_else(|| "The tray window is missing from the Tauri configuration".to_string())?;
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
        .map_err(|error| format!("Could not position the tray window: {error}"))?;
    window
        .show()
        .map_err(|error| format!("Could not show the tray window: {error}"))?;
    window
        .set_focus()
        .map_err(|error| format!("Could not focus the tray window: {error}"))?;
    set_poll_visibility(app);
    Ok(())
}

fn toggle_tray_window(app: &AppHandle, position: PopupPoint) {
    let Some(window) = app.get_webview_window(TRAY_LABEL) else {
        return;
    };
    if window.is_visible().unwrap_or(false) {
        let _ = hide_window(&window);
    } else if let Err(error) = show_tray_window(app, position) {
        eprintln!("parallax-desktop: {error}");
    }
}

fn update_tray_status(
    icon: &TrayIcon,
    status_item: &MenuItem<tauri::Wry>,
    pause_items: &[MenuItem<tauri::Wry>; 3],
    resume_item: &MenuItem<tauri::Wry>,
    payload: &Value,
) {
    let status = status_from_payload(payload);
    let label = status_text(&status);
    let reachable = !matches!(status, TrayStatus::NotReachable);
    let paused = matches!(status, TrayStatus::PausedUntil(_));
    let tracking_off = matches!(status, TrayStatus::TrackingOff);

    let _ = status_item.set_text(format!("Status: {label}"));
    let _ = icon.set_tooltip(Some(format!("Parallax — {label}")));
    for item in pause_items {
        let _ = item.set_enabled(reachable && !paused && !tracking_off);
    }
    let _ = resume_item.set_enabled(reachable && paused);
}

fn spawn_pause(duration: &'static str) {
    tauri::async_runtime::spawn(async move {
        if bridge::daemon_pause(duration.to_string()).await.is_err() {
            eprintln!("parallax-desktop: pause action failed");
        }
    });
}

fn spawn_resume() {
    tauri::async_runtime::spawn(async move {
        if bridge::daemon_resume().await.is_err() {
            eprintln!("parallax-desktop: resume action failed");
        }
    });
}

fn handle_tray_menu(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        "open" => {
            if let Err(error) = show_main_window(app, None) {
                eprintln!("parallax-desktop: {error}");
            }
        }
        "pause:half_hour" => spawn_pause("half_hour"),
        "pause:hour" => spawn_pause("hour"),
        "pause:tomorrow" => spawn_pause("tomorrow"),
        "resume" => spawn_resume(),
        "quit" => app.exit(0),
        _ => {}
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let status_item = MenuItem::with_id(app, "status", "Status: checking…", false, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open Parallax", true, None::<&str>)?;
    let pause_items = [
        MenuItem::with_id(app, PAUSE_IDS[0], "Pause 30 min", false, None::<&str>)?,
        MenuItem::with_id(app, PAUSE_IDS[1], "Pause 1 hour", false, None::<&str>)?,
        MenuItem::with_id(
            app,
            PAUSE_IDS[2],
            "Pause until tomorrow",
            false,
            None::<&str>,
        )?,
    ];
    let resume = MenuItem::with_id(app, "resume", "Resume", false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let first_separator = PredefinedMenuItem::separator(app)?;
    let second_separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &status_item,
            &first_separator,
            &open,
            &pause_items[0],
            &pause_items[1],
            &pause_items[2],
            &resume,
            &second_separator,
            &quit,
        ],
    )?;
    let icon_image = tauri::image::Image::from_bytes(include_bytes!("../icons/icon.png"))?;
    let app_for_click = app.clone();
    let icon = TrayIconBuilder::with_id("parallax")
        .icon(icon_image)
        .tooltip("Parallax — checking status")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(handle_tray_menu)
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

    let status_icon = icon.clone();
    let status_item_for_event = status_item.clone();
    let pause_items_for_event = pause_items.clone();
    let resume_for_event = resume.clone();
    app.listen("daemon://status", move |event| {
        let payload = serde_json::from_str::<Value>(event.payload()).unwrap_or(Value::Null);
        update_tray_status(
            &status_icon,
            &status_item_for_event,
            &pause_items_for_event,
            &resume_for_event,
            &payload,
        );
    });

    Ok(())
}

#[tauri::command]
fn app_info(app: AppHandle) -> Result<AppInfo, String> {
    app_info_for(&app)
}

#[tauri::command]
fn set_autostart(app: AppHandle, on: bool) -> Result<AppInfo, String> {
    let autolaunch = app.autolaunch();
    let result = if on {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
    result.map_err(|_| "Could not update the start-at-login setting".to_string())?;
    app_info_for(&app)
}

#[tauri::command]
fn open_main_window(app: AppHandle, page: Option<String>) -> Result<(), String> {
    show_main_window(&app, page.as_deref())
}

#[tauri::command]
fn hide_tray_window(app: AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window(TRAY_LABEL)
        .ok_or_else(|| "The tray window is unavailable".to_string())?;
    hide_window(&window)
}

#[tauri::command]
fn open_external(url: String) -> Result<(), String> {
    let url = validate_external_url(&url)?;
    open::that(url.as_str()).map_err(|_| "Could not open the link in your browser".to_string())
}

#[tauri::command]
fn window_minimize(app: AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window(MAIN_LABEL)
        .ok_or_else(|| "The main window is unavailable".to_string())?;
    window
        .minimize()
        .map_err(|error| format!("Could not minimize the main window: {error}"))?;
    set_poll_visibility(&app);
    Ok(())
}

#[tauri::command]
fn window_toggle_maximize(app: AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window(MAIN_LABEL)
        .ok_or_else(|| "The main window is unavailable".to_string())?;
    let result = if window.is_maximized().unwrap_or(false) {
        window.unmaximize()
    } else {
        window.maximize()
    };
    result.map_err(|error| format!("Could not change the main window size: {error}"))
}

#[tauri::command]
fn window_close_to_tray(app: AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window(MAIN_LABEL)
        .ok_or_else(|| "The main window is unavailable".to_string())?;
    hide_window(&window)
}

#[tauri::command]
fn quit_app(app: AppHandle) -> Result<(), String> {
    app.exit(0);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Err(error) = show_main_window(app, None) {
                eprintln!("parallax-desktop: {error}");
            }
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name("Parallax")
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            bridge::daemon_status,
            bridge::daemon_pause,
            bridge::daemon_resume,
            bridge::daemon_set_tracking,
            bridge::daemon_start,
            app_info,
            set_autostart,
            open_main_window,
            hide_tray_window,
            open_external,
            window_minimize,
            window_toggle_maximize,
            window_close_to_tray,
            quit_app
        ])
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } if window.label() == MAIN_LABEL => {
                api.prevent_close();
                let _ = window.hide();
                set_poll_visibility(window.app_handle());
            }
            WindowEvent::Focused(false) if window.label() == TRAY_LABEL => {
                let _ = window.hide();
                set_poll_visibility(window.app_handle());
            }
            _ => {}
        })
        .setup(|app| {
            build_tray(app.handle())?;
            bridge::spawn_status_poller(app.handle().clone());
            if let Err(error) = show_main_window(app.handle(), None) {
                eprintln!("parallax-desktop: {error}");
            }
            set_poll_visibility(app.handle());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run Parallax desktop");
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn tray_status_prioritizes_daemon_availability_and_pause_state() {
        assert_eq!(
            status_from_payload(&serde_json::json!({
                "reachable": false,
                "paused_until": 1_800_000_000,
                "tracking_off": true
            })),
            TrayStatus::NotReachable
        );
        assert_eq!(
            status_from_payload(&serde_json::json!({
                "reachable": true,
                "paused_until": 1_800_000_000,
                "tracking_off": true
            })),
            TrayStatus::PausedUntil(1_800_000_000)
        );
    }

    #[test]
    fn tray_status_reports_tracking_off_and_tracking() {
        assert_eq!(
            status_from_payload(&serde_json::json!({
                "reachable": true,
                "paused_until": null,
                "tracking_off": true
            })),
            TrayStatus::TrackingOff
        );
        assert_eq!(
            status_from_payload(&serde_json::json!({
                "reachable": true,
                "paused_until": null,
                "tracking_off": false
            })),
            TrayStatus::Tracking
        );
    }

    #[test]
    fn external_links_require_an_approved_https_origin() {
        assert!(validate_external_url("https://parallax.dino.icu/connect").is_ok());
        assert!(validate_external_url("http://parallax.dino.icu/connect").is_err());
        assert!(validate_external_url("https://parallax.dino.icu.evil.example/").is_err());
        assert!(validate_external_url("https://user@parallax.dino.icu/").is_err());
        assert!(validate_external_url("https://parallax.dino.icu:444/").is_err());
    }
}

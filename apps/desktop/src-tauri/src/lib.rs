mod bridge;
mod recorder;
mod tray;

use serde::Serialize;
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::ManagerExt as _;
use url::Url;

pub(crate) const TRAY_LABEL: &str = "tray";
const MAIN_LABEL: &str = "main";
const EXTERNAL_HTTPS_HOSTS: &[&str] = &["parallax.dino.icu"];

#[derive(Debug, Serialize)]
struct AppInfo {
    app_version: String,
    os: String,
    arch: String,
    autostart: bool,
    install_dir: Option<String>,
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

pub(crate) fn set_poll_visibility(app: &AppHandle) {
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

pub(crate) fn show_main_window(app: &AppHandle, page: Option<&str>) -> Result<(), String> {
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
        .plugin(recorder::shortcut_plugin())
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
            quit_app,
            recorder::recording_status,
            recorder::recording_sources,
            recorder::recording_start,
            recorder::recording_pause,
            recorder::recording_resume,
            recorder::recording_stop,
            recorder::recording_dismiss,
            recorder::recording_save,
            recorder::recording_hold,
            recorder::recording_discard,
            recorder::recording_set_settings,
            recorder::recording_list,
            recorder::recording_open,
            recorder::recording_frame,
            recorder::recording_set_forever,
            recorder::recording_delete,
            recorder::recording_edits,
            recorder::recording_edit,
            recorder::recording_erase_cut,
            recorder::recording_review_frame
        ])
        .on_window_event(|window, event| match event {
            // Neither window is ever destroyed by closing it: the app stays in the tray.
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                // The recorder decides when its indicator goes away.
                if window.label() == recorder::INDICATOR_LABEL {
                    return;
                }
                let _ = window.hide();
                set_poll_visibility(window.app_handle());
            }
            WindowEvent::Focused(false) if window.label() == TRAY_LABEL => {
                tray::hide_on_blur(window);
            }
            _ => {}
        })
        .setup(|app| {
            recorder::init(app.handle())?;
            tray::build_tray(app.handle())?;
            bridge::spawn_status_poller(app.handle().clone());
            if let Err(error) = show_main_window(app.handle(), None) {
                eprintln!("parallax-desktop: {error}");
            }
            set_poll_visibility(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to start Parallax desktop")
        .run(handle_run_event);
}

fn handle_run_event(app: &AppHandle, event: RunEvent) {
    match event {
        // Quit is only ever asked for by name (`app.exit`), which carries a code.
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        RunEvent::Exit => recorder::shutdown(app),
        // A Dock click while every window is hidden.
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => {
            if let Err(error) = show_main_window(app, None) {
                eprintln!("parallax-desktop: {error}");
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_links_require_an_approved_https_origin() {
        assert!(validate_external_url("https://parallax.dino.icu/connect").is_ok());
        assert!(validate_external_url("http://parallax.dino.icu/connect").is_err());
        assert!(validate_external_url("https://parallax.dino.icu.evil.example/").is_err());
        assert!(validate_external_url("https://user@parallax.dino.icu/").is_err());
        assert!(validate_external_url("https://parallax.dino.icu:444/").is_err());
    }
}

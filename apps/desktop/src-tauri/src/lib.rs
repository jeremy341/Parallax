mod alerts;
mod bridge;
mod floating;
mod focus_hint;
mod local_report;
mod notes;
mod notice;
mod prefs;
mod recorder;
mod repo;
mod search;
mod shortcuts;
mod snapshots;
mod timer;
mod tray;
mod updates;
#[cfg(any(target_os = "linux", test))]
mod webkit;
mod webviews;

use serde::Serialize;
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::ManagerExt as _;
use url::Url;

use webviews::{MAIN_LABEL, TRAY_LABEL};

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

/// Shows the main window from a place that runs on the main thread, where a window must not be created.
pub(crate) fn show_main_window_later(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(error) = webviews::open_main(&app, None) {
            eprintln!("parallax-desktop: {error}");
        }
    });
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

#[tauri::command(async)]
fn open_main_window(app: AppHandle, page: Option<String>) -> Result<(), String> {
    webviews::open_main(&app, page.as_deref())
}

#[tauri::command]
fn hide_tray_window(app: AppHandle) -> Result<(), String> {
    webviews::hide(&app, TRAY_LABEL)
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
    webviews::sync(&app, MAIN_LABEL);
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
    webviews::hide(&app, MAIN_LABEL)
}

#[tauri::command]
fn quit_app(app: AppHandle) -> Result<(), String> {
    app.exit(0);
    Ok(())
}

fn after_poll(app: &AppHandle) {
    webviews::discard_idle(app);
    notice::tick(app);
    updates::tick(app);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "linux")]
    webkit::guard_blank_window();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window_later(app);
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name("Parallax")
                .build(),
        )
        .plugin(shortcuts::plugin())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            bridge::daemon_status,
            bridge::daemon_pause,
            bridge::daemon_resume,
            bridge::daemon_set_tracking,
            bridge::daemon_set_window_kinds,
            bridge::daemon_set_programs,
            bridge::daemon_delete_programs,
            bridge::daemon_programs,
            bridge::daemon_start,
            local_report::local_report,
            app_info,
            set_autostart,
            open_main_window,
            hide_tray_window,
            open_external,
            window_minimize,
            window_toggle_maximize,
            window_close_to_tray,
            quit_app,
            tray::take_action_error,
            notice::notice_get,
            notice::notice_set,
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
            recorder::recording_timelapse_get,
            recorder::recording_timelapse_make,
            recorder::recording_timelapse_delete,
            recorder::recording_timelapse_open_folder,
            recorder::recording_review_frame,
            recorder::proof_list,
            recorder::proof_set,
            recorder::proof_prepare,
            recorder::proof_picture,
            recorder::proof_send,
            recorder::proof_withdraw,
            updates::update_status,
            updates::update_check,
            updates::update_install,
            snapshots::snapshot_take,
            snapshots::snapshot_pending,
            snapshots::snapshot_pending_picture,
            snapshots::snapshot_keep,
            snapshots::snapshot_discard,
            snapshots::snapshot_list,
            snapshots::snapshot_picture,
            snapshots::snapshot_delete,
            snapshots::snapshot_save_copy,
            snapshots::snapshot_open_folder,
            snapshots::snapshot_settings,
            snapshots::snapshot_set_settings,
            timer::timer_state,
            timer::timer_start,
            timer::timer_pause,
            timer::timer_resume,
            timer::timer_stop,
            timer::timer_skip,
            timer::timer_set_lengths,
            alerts::alerts_get,
            alerts::alerts_set,
            floating::float_get,
            floating::float_set,
            shortcuts::pause_shortcut_get,
            shortcuts::pause_shortcut_set,
            notes::notes_list,
            notes::note_add,
            notes::note_delete,
            search::search
        ])
        .on_window_event(|window, event| match event {
            // Neither window is ever destroyed by closing it: the app stays in the tray.
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                // The recorder decides when its indicator goes away.
                if window.label() == recorder::INDICATOR_LABEL {
                    return;
                }
                if window.label() == floating::LABEL {
                    floating::close_requested(window.app_handle());
                    return;
                }
                let _ = webviews::hide(window.app_handle(), window.label());
            }
            WindowEvent::Focused(false) if window.label() == TRAY_LABEL => {
                tray::hide_on_blur(window);
            }
            WindowEvent::Moved(position) if window.label() == floating::LABEL => {
                floating::moved(*position);
            }
            WindowEvent::Focused(false) if window.label() == floating::LABEL => {
                let app = window.app_handle().clone();
                tauri::async_runtime::spawn_blocking(move || floating::save_place(&app));
            }
            // Minimizing and restoring, also from the taskbar, arrive as a change of size.
            WindowEvent::Resized(_) | WindowEvent::Focused(true) => {
                webviews::sync(window.app_handle(), window.label());
            }
            _ => {}
        })
        .setup(|app| {
            recorder::init(app.handle())?;
            shortcuts::apply(app.handle());
            timer::init(app.handle());
            alerts::init(app.handle());
            floating::init(app.handle());
            tray::build_tray(app.handle())?;
            // After an update installed from the tray, the app comes back without a window.
            if !updates::take_stay_hidden(app.handle()) {
                if let Err(error) = webviews::open_first(app.handle()) {
                    eprintln!("parallax-desktop: {error}");
                }
            }
            updates::start(app.handle());
            bridge::spawn_status_poller(app.handle().clone(), after_poll);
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
        RunEvent::Exit => {
            floating::save_place(app);
            timer::shutdown();
            recorder::shutdown(app);
        }
        // A Dock click while every window is hidden.
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show_main_window_later(app),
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

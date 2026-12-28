/// Every command in `generate_handler!`. Naming them here makes Tauri ask for a permission for each, which the files in
/// `capabilities/` give to the windows that use it and to no other.
const COMMANDS: &[&str] = &[
    "daemon_status",
    "daemon_pause",
    "daemon_resume",
    "daemon_set_tracking",
    "daemon_start",
    "local_report",
    "app_info",
    "set_autostart",
    "open_main_window",
    "hide_tray_window",
    "open_external",
    "window_minimize",
    "window_toggle_maximize",
    "window_close_to_tray",
    "quit_app",
    "take_action_error",
    "notice_get",
    "notice_set",
    "recording_status",
    "recording_sources",
    "recording_start",
    "recording_pause",
    "recording_resume",
    "recording_stop",
    "recording_dismiss",
    "recording_save",
    "recording_hold",
    "recording_discard",
    "recording_set_settings",
    "recording_list",
    "recording_open",
    "recording_frame",
    "recording_set_forever",
    "recording_delete",
    "recording_edits",
    "recording_edit",
    "recording_erase_cut",
    "recording_review_frame",
    "proof_list",
    "proof_set",
    "proof_prepare",
    "proof_picture",
    "proof_send",
    "proof_withdraw",
];

fn main() {
    let app = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(app))
        .expect("failed to run the Tauri build step");
}

mod client;
// The daemon's side of the handshake, shared with it rather than written twice. Parts of it only the daemon uses.
#[allow(dead_code)]
#[path = "../../../../../tracker/crates/core/src/local_auth.rs"]
mod local_auth;
mod paths;
mod poller;
mod types;

#[cfg(test)]
mod tests;

pub use poller::{set_tray_visible, spawn_status_poller};
pub use types::{DaemonStatus, ProgramDay};

use client::{BridgeClient, BridgeError, PauseDuration};

/// Where the tracker keeps its log on this computer.
pub fn data_dir() -> std::path::PathBuf {
    paths::data_dir_for(
        paths::OperatingSystem::current(),
        &paths::ProcessEnvironment,
    )
}

/// The tracker's status as it is now. Blocks.
pub(crate) fn observe() -> DaemonStatus {
    BridgeClient::new().observe()
}

/// A call about proof requests (`tracker/docs/proof.md`), which the tracker passes on to the server. Blocks.
pub fn proof_call(
    post: bool,
    path: &str,
    body: Option<(&str, &[u8])>,
) -> Result<(u16, Vec<u8>), String> {
    BridgeClient::new()
        .proof(post, path, body)
        .map_err(|error| error.to_string())
}

/// `proof_call` to a tracker with a data folder and port of its own, for the end-to-end run.
#[cfg(all(test, windows))]
pub fn proof_call_at(
    dir: &std::path::Path,
    port: u16,
    post: bool,
    path: &str,
    body: Option<(&str, &[u8])>,
) -> Result<(u16, Vec<u8>), String> {
    struct Folder(std::ffi::OsString);
    impl paths::Environment for Folder {
        fn value(&self, key: &str) -> Option<std::ffi::OsString> {
            (key == "PARALLAX_DIR").then(|| self.0.clone())
        }
    }
    let folder = std::sync::Arc::new(Folder(dir.into()));
    BridgeClient::with_environment(folder, paths::OperatingSystem::Windows, port)
        .proof(post, path, body)
        .map_err(|error| error.to_string())
}

/// The installed command-line tracker, which reports what this computer counted.
pub fn cli_path() -> Option<std::path::PathBuf> {
    paths::cli_path(
        paths::OperatingSystem::current(),
        &paths::ProcessEnvironment,
    )
}

async fn run_command(
    operation: impl FnOnce() -> Result<DaemonStatus, BridgeError> + Send + 'static,
) -> Result<DaemonStatus, String> {
    tauri::async_runtime::spawn_blocking(operation)
        .await
        .map_err(|_| "The daemon operation could not be completed.".to_string())?
        .map_err(|error| error.to_string())
}

async fn run_state_change(
    operation: impl FnOnce() -> Result<DaemonStatus, BridgeError> + Send + 'static,
) -> Result<DaemonStatus, String> {
    let status = run_command(operation).await?;
    poller::emit_status(&status);
    Ok(status)
}

#[tauri::command]
pub async fn daemon_status() -> Result<DaemonStatus, String> {
    run_command(|| Ok(BridgeClient::new().observe())).await
}

#[tauri::command]
pub async fn daemon_pause(duration: String) -> Result<DaemonStatus, String> {
    let duration = PauseDuration::parse(&duration).map_err(|error| error.to_string())?;
    run_state_change(move || BridgeClient::new().pause(duration)).await
}

#[tauri::command]
pub async fn daemon_resume() -> Result<DaemonStatus, String> {
    run_state_change(|| BridgeClient::new().resume()).await
}

#[tauri::command]
pub async fn daemon_set_tracking(on: bool) -> Result<DaemonStatus, String> {
    run_state_change(move || BridgeClient::new().set_tracking(on)).await
}

#[tauri::command]
pub async fn daemon_set_window_kinds(on: bool) -> Result<DaemonStatus, String> {
    run_state_change(move || BridgeClient::new().set_window_kinds(on)).await
}

#[tauri::command]
pub async fn daemon_set_programs(on: bool) -> Result<DaemonStatus, String> {
    run_state_change(move || BridgeClient::new().set_programs(on)).await
}

#[tauri::command]
pub async fn daemon_delete_programs() -> Result<DaemonStatus, String> {
    run_state_change(|| BridgeClient::new().delete_programs()).await
}

#[tauri::command]
pub async fn daemon_programs(date: Option<String>) -> Result<ProgramDay, String> {
    tauri::async_runtime::spawn_blocking(move || BridgeClient::new().programs(date.as_deref()))
        .await
        .map_err(|_| "The daemon operation could not be completed.".to_string())?
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn daemon_start() -> Result<DaemonStatus, String> {
    run_state_change(|| BridgeClient::new().start()).await
}

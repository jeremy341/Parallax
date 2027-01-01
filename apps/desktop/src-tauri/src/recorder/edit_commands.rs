//! What the page can ask for about edits. Nothing here sends anything anywhere, and nothing writes down what was cut.
//! Sending for a proof request is in `proof.rs`.

use tauri::ipc::Response;
use tauri::{AppHandle, Manager, State};

use super::edit::{Change, Edited};
use super::{change_written, lock, sweep, Shared};

/// The edits of a kept recording, and what a reviewer would get of it.
#[tauri::command(async)]
pub fn recording_edits(shared: State<'_, Shared>, id: String) -> Result<Edited, String> {
    lock(&shared.inner).recorder.edited(&id)
}

#[tauri::command(async)]
pub fn recording_edit(app: AppHandle, id: String, change: Change) -> Result<Edited, String> {
    let (edited, _, written) = change_written(&app, |inner| inner.recorder.edit(&id, change));
    // A time-lapse made before the edit may show what is hidden now.
    sweep(&app);
    if !written {
        return Err("Could not save the change to the disk. It is tried again.".to_string());
    }
    edited?;
    // Again, now that the pictures taken before are on the disk.
    lock(&app.state::<Shared>().inner).recorder.edited(&id)
}

/// Deletes the pictures inside the cuts of a recording for good.
#[tauri::command(async)]
pub fn recording_erase_cut(app: AppHandle, id: String) -> Result<Edited, String> {
    let (edited, _, written) = change_written(&app, |inner| inner.recorder.erase_cut(&id));
    sweep(&app);
    if !written {
        return Err("Some pictures could not be deleted yet. It is tried again.".to_string());
    }
    edited?;
    lock(&app.state::<Shared>().inner).recorder.edited(&id)
}

/// One picture as a reviewer would get it, found by its source time. The page keeps it in memory only.
#[tauri::command(async)]
pub fn recording_review_frame(
    shared: State<'_, Shared>,
    id: String,
    at_ms: i64,
) -> Result<Response, String> {
    let picture = lock(&shared.inner).recorder.review_picture(&id, at_ms)?;
    picture.open().map(Response::new)
}

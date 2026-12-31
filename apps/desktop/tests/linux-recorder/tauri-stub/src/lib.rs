//! All the recorder's platform files take from Tauri.

pub struct WebviewWindow;

impl WebviewWindow {
    pub fn set_visible_on_all_workspaces(&self, _: bool) -> Result<(), ()> {
        Ok(())
    }
}

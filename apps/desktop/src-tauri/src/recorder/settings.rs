//! What the user can choose about the replay buffer. Kept in one small file beside the footage.

use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

const FILE: &str = "settings.json";
pub const LENGTHS: [u32; 3] = [5, 15, 30];
pub const SHORTCUTS: [&str; 3] = ["Ctrl+Alt+F10", "Ctrl+Shift+F9", "Alt+F10"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// How far back the buffer goes.
    pub buffer_min: u32,
    /// How much the save button and the shortcut save.
    pub save_min: u32,
    /// Works in every app while capture is on. Nothing if it is off.
    pub shortcut: Option<String>,
    /// Keep sessions of project work without being asked.
    pub keep_sessions: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            buffer_min: 15,
            save_min: 15,
            shortcut: Some(SHORTCUTS[0].to_string()),
            keep_sessions: true,
        }
    }
}

impl Settings {
    /// Values this version does not offer become ones it does.
    fn checked(mut self) -> Self {
        let standard = Self::default();
        if !LENGTHS.contains(&self.buffer_min) {
            self.buffer_min = standard.buffer_min;
        }
        self.save_min = self.save_min.clamp(1, self.buffer_min);
        let offered = |keys: &String| SHORTCUTS.contains(&keys.as_str());
        if self.shortcut.as_ref().is_some_and(|keys| !offered(keys)) {
            self.shortcut = standard.shortcut;
        }
        self
    }

    pub fn load(folder: &Path) -> Self {
        let json = fs::read(folder.join(FILE)).unwrap_or_default();
        let read: Settings = serde_json::from_slice(&json).unwrap_or_default();
        read.checked()
    }

    pub fn save(self, folder: &Path) -> io::Result<Self> {
        let checked = self.checked();
        fs::create_dir_all(folder)?;
        let new = folder.join("settings.tmp");
        fs::write(&new, serde_json::to_vec_pretty(&checked)?)?;
        fs::rename(new, folder.join(FILE))?;
        Ok(checked)
    }

    pub fn buffer_ms(&self) -> u64 {
        u64::from(self.buffer_min) * 60_000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_or_odd_file_gives_values_that_are_offered() {
        let folder = std::env::temp_dir().join(format!("parallax-settings-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        assert_eq!(Settings::load(&folder), Settings::default());

        let odd = Settings {
            buffer_min: 5,
            save_min: 60,
            shortcut: Some("A".to_string()),
            keep_sessions: false,
        };
        let saved = odd.save(&folder).unwrap();
        assert_eq!((saved.buffer_min, saved.save_min), (5, 5));
        assert_eq!(saved.shortcut.as_deref(), Some(SHORTCUTS[0]));
        assert!(!saved.keep_sessions);
        assert_eq!(Settings::load(&folder), saved);

        let endless = Settings {
            buffer_min: 100_000,
            shortcut: None,
            ..Settings::default()
        };
        let saved = endless.save(&folder).unwrap();
        assert_eq!((saved.buffer_min, saved.shortcut), (15, None));
        fs::write(folder.join(FILE), "{\"buffer_min\":").unwrap();
        assert_eq!(Settings::load(&folder), Settings::default());
        let _ = fs::remove_dir_all(&folder);
    }
}

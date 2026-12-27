//! What the user can choose about the replay buffer. Kept in one small file beside the footage.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::private::{self, usual_apps};

const FILE: &str = "settings.json";
/// An hour is about 360 pictures, well within `LIMIT_BYTES`.
pub const LENGTHS: [u32; 4] = [5, 15, 30, 60];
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
    /// Names of programs that are never captured. A picture they have a window in is not taken.
    pub exclude_apps: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            buffer_min: 15,
            save_min: 15,
            shortcut: Some(SHORTCUTS[0].to_string()),
            keep_sessions: true,
            exclude_apps: usual_apps(),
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
        self.exclude_apps = private::checked(self.exclude_apps);
        self
    }

    pub fn load(folder: &Path) -> Self {
        let json = fs::read(folder.join(FILE)).unwrap_or_default();
        let read: Settings = serde_json::from_slice(&json).unwrap_or_default();
        read.checked()
    }

    /// What is to be written, and where. Whoever writes it forces it to the disk: losing this file to a power cut
    /// would capture apps the user excluded.
    pub fn encoded(self, folder: &Path) -> serde_json::Result<(Self, PathBuf, Vec<u8>)> {
        let checked = self.checked();
        let json = serde_json::to_vec_pretty(&checked)?;
        Ok((checked, folder.join(FILE), json))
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
            exclude_apps: vec!["Signal.exe".to_string(), "signal".to_string()],
        };
        fs::create_dir_all(&folder).unwrap();
        let save = |settings: Settings| {
            let (saved, file, json) = settings.encoded(&folder).unwrap();
            fs::write(file, json).unwrap();
            saved
        };
        let saved = save(odd);
        assert_eq!((saved.buffer_min, saved.save_min), (5, 5));
        assert_eq!(saved.shortcut.as_deref(), Some(SHORTCUTS[0]));
        assert!(!saved.keep_sessions);
        assert_eq!(saved.exclude_apps, ["Signal"]);
        assert_eq!(Settings::load(&folder), saved);

        let hour = Settings {
            buffer_min: 60,
            save_min: 60,
            ..Settings::default()
        };
        let saved = save(hour);
        assert_eq!((saved.buffer_min, saved.save_min), (60, 60));
        assert_eq!(Settings::load(&folder).buffer_ms(), 3_600_000);
        let endless = Settings {
            buffer_min: 100_000,
            shortcut: None,
            ..Settings::default()
        };
        let saved = save(endless);
        assert_eq!((saved.buffer_min, saved.shortcut), (15, None));
        // From before apps could be excluded, and with the user's own empty list.
        fs::write(folder.join(FILE), "{\"buffer_min\":5}").unwrap();
        assert_eq!(Settings::load(&folder).exclude_apps, usual_apps());
        fs::write(folder.join(FILE), "{\"exclude_apps\":[]}").unwrap();
        assert!(Settings::load(&folder).exclude_apps.is_empty());
        fs::write(folder.join(FILE), "{\"buffer_min\":").unwrap();
        assert_eq!(Settings::load(&folder), Settings::default());
        let _ = fs::remove_dir_all(&folder);
    }
}

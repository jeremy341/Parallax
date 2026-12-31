//! Which programs were in front, for the desktop app's day view (tracker/docs/programs-in-front.md). Kept in one file in
//! the data directory and nowhere else: not in the event log, never uploaded, never logged. Program names only, never a
//! window's title or address. Off until the person turns it on.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use chrono::{DateTime, Local, NaiveDate, Timelike};
use parallax_core::account::atomic_write_private;
use serde::{Deserialize, Serialize};

use crate::diag::diag;
use crate::window_kind::Setting;

pub const FILE: &str = "programs.json";
const SETTING: &str = "programs-setting.json";
/// Days kept, today included.
const DAYS: u64 = 90;
const SAVE_EVERY: Duration = Duration::from_secs(60);

/// The program in front, and the project its window shows, where known.
pub type Front = (String, Option<String>);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Row {
    /// Local, YYYY-MM-DD.
    pub day: String,
    /// Local, 0 to 23.
    pub hour: u32,
    pub program: String,
    pub project: Option<String>,
    pub seconds: f64,
}

#[derive(Default)]
struct Store {
    seconds: BTreeMap<(String, u32, String, Option<String>), f64>,
    changed: bool,
    saved: Option<Instant>,
}

impl Store {
    fn prune(&mut self, today: NaiveDate) {
        let Some(first) = today.checked_sub_days(chrono::Days::new(DAYS - 1)) else { return };
        let (first, before) = (first.to_string(), self.seconds.len());
        self.seconds.retain(|k, _| k.0 >= first);
        self.changed |= self.seconds.len() != before;
    }

    fn rows(&self) -> impl Iterator<Item = Row> + '_ {
        self.seconds.iter().map(|((day, hour, program, project), &seconds)| Row { day: day.clone(), hour: *hour, program: program.clone(), project: project.clone(), seconds })
    }
}

pub struct Kept {
    pub setting: Setting,
    path: PathBuf,
    store: Mutex<Store>,
}

impl Kept {
    pub fn open(dir: &Path) -> Arc<Kept> {
        let path = dir.join(FILE);
        let rows: Vec<Row> = fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let mut store = Store { seconds: rows.into_iter().map(|r| ((r.day, r.hour, r.program, r.project), r.seconds)).collect(), ..Store::default() };
        store.prune(Local::now().date_naive());
        let kept = Kept { setting: Setting::named(dir, SETTING), path, store: Mutex::new(store) };
        kept.save(true);
        Arc::new(kept)
    }

    fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `seconds` in front from `at`, in the local hour it began.
    pub fn add(&self, front: &Front, at: f64, seconds: f64) {
        let Some(at) = DateTime::from_timestamp(at as i64, 0).map(|t| t.with_timezone(&Local)) else { return };
        let mut store = self.store();
        *store.seconds.entry((at.date_naive().to_string(), at.hour(), display_name(&front.0), front.1.clone())).or_default() += seconds;
        store.changed = true;
    }

    pub fn day(&self, day: NaiveDate) -> Vec<Row> {
        let day = day.to_string();
        self.store().rows().filter(|r| r.day == day).collect()
    }

    pub fn any(&self) -> bool {
        !self.store().seconds.is_empty()
    }

    /// Writes what changed, at most every minute unless `now`, and lets go of what is too old.
    pub fn save(&self, now: bool) {
        let mut store = self.store();
        if !now && store.saved.is_some_and(|at| at.elapsed() < SAVE_EVERY) {
            return;
        }
        store.saved = Some(Instant::now());
        store.prune(Local::now().date_naive());
        if !store.changed {
            return;
        }
        let rows: Vec<Row> = store.rows().collect();
        let written = serde_json::to_vec(&rows).map_err(io::Error::from).and_then(|b| atomic_write_private(&self.path, &b));
        match written {
            Ok(()) => store.changed = false,
            Err(e) => diag!("parallaxd: could not save {FILE}: {e}"),
        }
    }

    /// Deletes everything kept. The setting stays as it is.
    pub fn delete(&self) -> io::Result<()> {
        let mut store = self.store();
        match fs::remove_file(&self.path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        *store = Store::default();
        Ok(())
    }
}

const NAMES: &[(&str, &str)] = &[
    ("code", "VS Code"), ("code-insiders", "VS Code Insiders"), ("codium", "VSCodium"), ("chrome", "Chrome"), ("google-chrome", "Chrome"),
    ("msedge", "Edge"), ("microsoft-edge", "Edge"), ("brave-browser", "Brave"), ("windowsterminal", "Windows Terminal"), ("explorer", "File Explorer"),
    ("devenv", "Visual Studio"), ("idea64", "IntelliJ IDEA"), ("pycharm64", "PyCharm"), ("webstorm64", "WebStorm"), ("rustrover64", "RustRover"),
    ("winword", "Word"), ("powerpnt", "PowerPoint"), ("olk", "Outlook"), ("ms-teams", "Teams"), ("zoom.us", "Zoom"), ("iterm2", "iTerm"),
    ("t3-code", "T3 Code"), ("t3code", "T3 Code"), ("com.t3tools.t3code", "T3 Code"), ("vlc", "VLC"), ("obs64", "OBS"),
];

/// A program's name as a person would say it, from the name of its process.
fn display_name(app: &str) -> String {
    if let Some((_, name)) = NAMES.iter().find(|(n, _)| *n == app) {
        return name.to_string();
    }
    // Linux and Mac ids like `org.gnome.nautilus` end with the name.
    let app = if ["com.", "org.", "net.", "io.", "dev."].iter().any(|p| app.starts_with(p)) { app.rsplit('.').next().unwrap_or(app) } else { app };
    let words: Vec<String> = app
        .split(['-', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map_or_else(String::new, |first| first.to_uppercase().chain(c).collect())
        })
        .collect();
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("parallax-programs-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn seconds_add_up_by_hour_and_stay_over_a_restart_until_deleted() {
        let dir = dir("add");
        let kept = Kept::open(&dir);
        assert!(!kept.setting.on(), "off until turned on");
        let at = crate::now().floor();
        let front = ("code".to_string(), Some("ada/site".to_string()));
        kept.add(&front, at, 10.0);
        kept.add(&front, at, 5.0);
        kept.add(&("google-chrome".into(), None), at, 3.0);
        kept.save(true);
        let day = DateTime::from_timestamp(at as i64, 0).unwrap().with_timezone(&Local).date_naive();
        let got: Vec<(String, Option<String>, f64)> = Kept::open(&dir).day(day).into_iter().map(|r| (r.program, r.project, r.seconds)).collect();
        assert_eq!(got, [("Chrome".into(), None, 3.0), ("VS Code".into(), Some("ada/site".into()), 15.0)]);
        kept.delete().unwrap();
        assert!(!dir.join(FILE).exists() && kept.day(day).is_empty());
        kept.delete().unwrap();
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn days_over_ninety_old_are_deleted_even_while_off() {
        let dir = dir("old");
        let today = Local::now().date_naive();
        let row = |ago| Row { day: (today - chrono::Days::new(ago)).to_string(), hour: 1, program: "Code".into(), project: None, seconds: 1.0 };
        fs::write(dir.join(FILE), serde_json::to_vec(&[row(90), row(89), row(0)]).unwrap()).unwrap();
        let kept = Kept::open(&dir);
        assert!(!kept.setting.on());
        let stored: Vec<Row> = serde_json::from_slice(&fs::read(dir.join(FILE)).unwrap()).unwrap();
        assert_eq!(stored, [row(89), row(0)]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_name_reads_as_a_person_would_say_it() {
        for (app, name) in [("code", "VS Code"), ("discord", "Discord"), ("org.gnome.nautilus", "Nautilus"), ("some-tool_x", "Some Tool X"), ("", "")] {
            assert_eq!(display_name(app), name);
        }
    }
}

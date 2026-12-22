use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::diag::diag;
use parallax_core::exclude::Exclusions;
use serde::{Deserialize, Serialize};

const FILE: &str = "project-ids.json";
const MAX_ROOTS: usize = 512;
// Root reports recur every few seconds, so persist their eviction order periodically.
const SAVE_RECENCY_SECS: f64 = 5.0 * 60.0;

#[derive(Serialize, Deserialize)]
struct Seen {
    id: String,
    at: f64,
}

pub struct ProjectIds {
    path: PathBuf,
    roots: HashMap<String, Seen>,
    saved_at: f64,
    warned_save: bool,
}

fn is_repo(id: &str) -> bool {
    id.contains('/')
}

impl ProjectIds {
    pub fn load(dir: &Path) -> ProjectIds {
        let path = dir.join(FILE);
        let roots: HashMap<String, Seen> = fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let saved_at = roots
            .values()
            .map(|seen: &Seen| seen.at)
            .fold(0.0, f64::max);
        ProjectIds {
            path,
            roots,
            saved_at,
            warned_save: false,
        }
    }

    /// A repo id never gives way to a bare folder name: that only happens when the remote can't be read for a moment, or was removed.
    pub fn observe(&mut self, root: &Path, id: &str, now: f64) -> Option<String> {
        let key = root.to_string_lossy().into_owned();
        if let Some(seen) = self.roots.get_mut(&key) {
            if seen.id == id || (is_repo(&seen.id) && !is_repo(id)) {
                seen.at = now;
                if now - self.saved_at >= SAVE_RECENCY_SECS {
                    self.save(now);
                }
                return None;
            }
        }
        let old = match self.roots.get_mut(&key) {
            Some(seen) => Some(std::mem::replace(&mut seen.id, id.to_string())),
            None => {
                self.roots.insert(
                    key,
                    Seen {
                        id: id.to_string(),
                        at: now,
                    },
                );
                self.evict();
                None
            }
        };
        self.save(now);
        old
    }

    pub fn forget(&mut self, ex: &Exclusions) {
        let before = self.roots.len();
        self.roots.retain(|root, _| !ex.covers(Path::new(root)));
        if self.roots.len() != before {
            self.save(crate::now());
        }
    }

    fn evict(&mut self) {
        while self.roots.len() > MAX_ROOTS {
            let oldest = self
                .roots
                .iter()
                .min_by(|a, b| a.1.at.total_cmp(&b.1.at))
                .map(|(k, _)| k.clone());
            match oldest {
                Some(k) => self.roots.remove(&k),
                None => break,
            };
        }
    }

    fn save(&mut self, at: f64) {
        let text = match serde_json::to_vec(&self.roots) {
            Ok(text) => text,
            Err(e) => {
                if !self.warned_save {
                    diag!("parallaxd: warning: could not serialize project IDs: {e}");
                    self.warned_save = true;
                }
                return;
            }
        };
        let tmp = self.path.with_extension("json.tmp");
        if let Err(e) = fs::write(&tmp, text).and_then(|()| fs::rename(&tmp, &self.path)) {
            let _ = fs::remove_file(&tmp);
            if !self.warned_save {
                diag!("parallaxd: warning: could not save project IDs: {e}");
                self.warned_save = true;
            }
            return;
        }
        self.saved_at = at;
        self.warned_save = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("parallax-ids-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_root_that_gains_a_remote_or_is_renamed_reports_its_old_id_once() {
        let dir = tmp("rename");
        let root = Path::new("/home/ada/Projects/game");
        let mut ids = ProjectIds::load(&dir);
        assert_eq!(ids.observe(root, "game", 1.0), None);
        assert_eq!(ids.observe(root, "game", 2.0), None);
        assert_eq!(ids.observe(root, "ada/game", 3.0).as_deref(), Some("game"));
        assert_eq!(ids.observe(root, "ada/game", 4.0), None);
        assert_eq!(
            ids.observe(root, "ada/space-game", 5.0).as_deref(),
            Some("ada/game")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_repo_id_never_falls_back_to_the_folder_name() {
        let dir = tmp("fallback");
        let root = Path::new("/home/ada/Projects/game");
        let mut ids = ProjectIds::load(&dir);
        ids.observe(root, "ada/game", 1.0);
        assert_eq!(ids.observe(root, "game", 2.0), None);
        assert_eq!(ids.observe(root, "ada/game", 3.0), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ids_survive_a_restart_and_roots_are_kept_apart() {
        let dir = tmp("restart");
        let (a, b) = (Path::new("/p/a"), Path::new("/p/b"));
        let mut ids = ProjectIds::load(&dir);
        ids.observe(a, "a", 1.0);
        ids.observe(b, "b", 1.0);
        let mut ids = ProjectIds::load(&dir);
        assert_eq!(ids.observe(a, "ada/a", 2.0).as_deref(), Some("a"));
        assert_eq!(ids.observe(b, "b", 2.0), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_least_recently_seen_roots_are_forgotten_first_after_restart() {
        let dir = tmp("evict");
        let mut ids = ProjectIds::load(&dir);
        for i in 0..MAX_ROOTS {
            ids.observe(Path::new(&format!("/p/{i}")), &format!("p{i}"), i as f64);
        }
        ids.observe(Path::new("/p/0"), "p0", 10_000.0);
        drop(ids);

        let mut ids = ProjectIds::load(&dir);
        ids.observe(Path::new("/p/new"), "new", 10_001.0);

        let saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dir.join(FILE)).unwrap()).unwrap();
        let roots = saved.as_object().unwrap();
        assert_eq!(roots.len(), MAX_ROOTS);
        assert!(
            roots.contains_key("/p/0"),
            "the recently seen root should survive eviction"
        );
        assert!(
            !roots.contains_key("/p/1"),
            "the least recently seen root should be evicted"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}

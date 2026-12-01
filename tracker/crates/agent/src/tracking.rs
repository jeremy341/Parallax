use std::io;
use std::path::PathBuf;
use std::sync::RwLock;

use parallax_core::tracking::TrackingState;

pub struct Tracking {
    dir: PathBuf,
    state: RwLock<(TrackingState, u64)>,
    load_error: Option<(f64, String)>,
}

impl Tracking {
    pub fn open(dir: PathBuf) -> Self {
        let (state, load_error) = match TrackingState::load(&dir) {
            Ok(state) => (state, None),
            Err(e) => (TrackingState::default(), Some((crate::now(), e.to_string()))),
        };
        Self { state: RwLock::new((state, 0)), dir, load_error }
    }

    pub fn load_error(&self) -> Option<&str> {
        self.load_error.as_ref().map(|(_, reason)| reason.as_str())
    }

    pub fn off_since(&self) -> Option<f64> {
        self.load_error.as_ref().map(|(at, _)| *at)
            .or_else(|| self.state.read().unwrap_or_else(|e| e.into_inner()).0.off_since())
    }

    pub fn active(&self) -> bool {
        self.off_since().is_none()
    }

    pub fn allows(&self, at: f64) -> bool {
        self.load_error.is_none() && self.state.read().is_ok_and(|s| s.0.allows(at))
    }

    pub fn last_enabled_at(&self) -> Option<f64> {
        self.state.read().ok().and_then(|s| s.0.last_enabled_at())
    }

    pub fn allows_second(&self, at: i64) -> bool {
        self.load_error.is_none() && self.state.read().is_ok_and(|s| s.0.allows_second(at))
    }

    pub fn epoch(&self) -> u64 {
        self.state.read().unwrap_or_else(|e| e.into_inner()).1
    }

    pub fn set(&self, enabled: bool, at: f64) -> io::Result<bool> {
        if let Some(reason) = self.load_error() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, reason));
        }
        let mut state = self.state.write().unwrap_or_else(|e| e.into_inner());
        if state.0.set(&self.dir, enabled, at)? {
            state.1 += 1;
            return Ok(true);
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_preference_fails_closed_and_is_not_overwritten() {
        let path = std::env::temp_dir().join(format!("parallax-tracking-bad-state-{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        let file = path.join("tracking.json");
        std::fs::write(&file, b"{not valid").unwrap();
        let t = Tracking::open(path.clone());
        assert!(t.load_error().is_some());
        assert!(!t.active());
        assert!(!t.allows(100.0));
        assert!(!t.allows_second(100));
        assert!(t.set(true, 200.0).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"{not valid");
        for data in [r#"{"gaps":[]}"#, r#"{"off_since":null,"gaps":[[200,100]]}"#] {
            std::fs::write(&file, data).unwrap();
            assert!(!Tracking::open(path.clone()).active());
        }
        let _ = std::fs::remove_file(file);
        let _ = std::fs::remove_dir(path);
    }

    #[test]
    fn a_transient_write_failure_does_not_change_the_visible_or_saved_preference() {
        let path = std::env::temp_dir().join(format!("parallax-tracking-disk-{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        let t = Tracking::open(path.clone());
        // Block replacement of the actual destination, independent of how the
        // atomic writer chooses its temporary filename.
        let saved = path.join("tracking.json");
        std::fs::create_dir(&saved).unwrap();
        assert!(t.set(false, 100.0).is_err());
        assert!(t.active());
        std::fs::remove_dir(&saved).unwrap();
        assert!(Tracking::open(path.clone()).active());
        t.set(false, 100.0).unwrap();

        let backup = path.join("saved-tracking.json");
        std::fs::rename(&saved, &backup).unwrap();
        std::fs::create_dir(&saved).unwrap();
        assert!(t.set(true, 200.0).is_err());
        assert!(!t.active());
        std::fs::remove_dir(&saved).unwrap();
        std::fs::rename(&backup, &saved).unwrap();
        assert!(!Tracking::open(path.clone()).active());
        t.set(true, 300.0).unwrap();
        assert!(t.active());
        assert!(!t.allows(250.0));
        let _ = std::fs::remove_file(path.join("tracking.json"));
        let _ = std::fs::remove_dir(path);
    }

    #[test]
    fn off_survives_a_restart_and_historical_backfill_stays_off() {
        let path = std::env::temp_dir().join(format!("parallax-tracking-state-{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        let t = Tracking::open(path.clone());
        assert!(t.active());
        assert!(t.set(false, 100.0).unwrap());
        assert!(!t.set(false, 110.0).unwrap());
        drop(t);
        let t = Tracking::open(path.clone());
        assert_eq!(t.off_since(), Some(100.0));
        assert!(!t.allows(120.0));
        assert!(t.set(true, 160.0).unwrap());
        assert_eq!(t.epoch(), 1);
        assert!(t.allows(99.0));
        assert!(!t.allows(100.0));
        assert!(!t.allows(159.0));
        assert!(t.allows(160.0));
        let t = Tracking::open(path.clone());
        assert!(t.active());
        assert!(!t.allows(120.0));
        let _ = std::fs::remove_file(path.join("tracking.json"));
        let _ = std::fs::remove_dir(&path);
    }
}

use std::io;
use std::path::PathBuf;
use std::sync::RwLock;

use parallax_core::tracking::TrackingState;

pub struct Tracking {
    dir: PathBuf,
    state: RwLock<(TrackingState, u64)>,
}

impl Tracking {
    pub fn open(dir: PathBuf) -> io::Result<Self> {
        Ok(Self { state: RwLock::new((TrackingState::load(&dir)?, 0)), dir })
    }

    pub fn off_since(&self) -> Option<f64> {
        self.state.read().unwrap_or_else(|e| e.into_inner()).0.off_since()
    }

    pub fn active(&self) -> bool {
        self.off_since().is_none()
    }

    pub fn allows(&self, at: f64) -> bool {
        self.state.read().is_ok_and(|s| s.0.allows(at))
    }

    pub fn last_enabled_at(&self) -> Option<f64> {
        self.state.read().ok().and_then(|s| s.0.last_enabled_at())
    }

    pub fn allows_second(&self, at: i64) -> bool {
        self.state.read().is_ok_and(|s| s.0.allows_second(at))
    }

    pub fn epoch(&self) -> u64 {
        self.state.read().unwrap_or_else(|e| e.into_inner()).1
    }

    pub fn set(&self, enabled: bool, at: f64) -> io::Result<bool> {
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
    fn off_survives_a_restart_and_historical_backfill_stays_off() {
        let path = std::env::temp_dir().join(format!("parallax-tracking-state-{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        let t = Tracking::open(path.clone()).unwrap();
        assert!(t.active());
        assert!(t.set(false, 100.0).unwrap());
        assert!(!t.set(false, 110.0).unwrap());
        drop(t);
        let t = Tracking::open(path.clone()).unwrap();
        assert_eq!(t.off_since(), Some(100.0));
        assert!(!t.allows(120.0));
        assert!(t.set(true, 160.0).unwrap());
        assert_eq!(t.epoch(), 1);
        assert!(t.allows(99.0));
        assert!(!t.allows(100.0));
        assert!(!t.allows(159.0));
        assert!(t.allows(160.0));
        let t = Tracking::open(path.clone()).unwrap();
        assert!(t.active());
        assert!(!t.allows(120.0));
        let _ = std::fs::remove_file(path.join("tracking.json"));
        let _ = std::fs::remove_dir(&path);
    }
}

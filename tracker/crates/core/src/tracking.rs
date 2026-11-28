use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};

const FILE: &str = "tracking.json";

/// Device-local preference, independent of account, temporary pause, and upstream editor routing.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TrackingState {
    off_since: Option<f64>,
    gaps: Vec<(f64, f64)>,
}

impl TrackingState {
    pub fn load(dir: &Path) -> io::Result<Self> {
        match fs::read(dir.join(FILE)) {
            Ok(data) => {
                let invalid = || io::Error::new(io::ErrorKind::InvalidData, "invalid tracking preference");
                let data: serde_json::Value = serde_json::from_slice(&data)?;
                if data.get("off_since").is_none() {
                    return Err(invalid());
                }
                let state: Self = serde_json::from_value(data)?;
                if state.off_since.is_some_and(|at| at < 0.0)
                    || state.gaps.iter().any(|&(start, end)| start < 0.0 || start > end)
                {
                    return Err(invalid());
                }
                Ok(state)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    pub fn off_since(&self) -> Option<f64> {
        self.off_since
    }

    pub fn allows(&self, at: f64) -> bool {
        self.off_since.is_none() && self.outside_gaps(at)
    }

    pub fn last_enabled_at(&self) -> Option<f64> {
        self.gaps.last().map(|&(_, end)| end)
    }

    pub fn allows_second(&self, at: i64) -> bool {
        let at = at as f64;
        self.off_since.is_none() && !self.gaps.iter().any(|&(start, end)| at < end && start < at + 1.0)
    }

    fn outside_gaps(&self, at: f64) -> bool {
        !self.gaps.iter().any(|&(start, end)| start <= at && at < end)
    }

    /// Persist before acknowledging the change. Never remove or rewrite recorded events.
    pub fn set(&mut self, dir: &Path, enabled: bool, at: f64) -> io::Result<bool> {
        if enabled == self.off_since.is_none() {
            return Ok(false);
        }
        let mut next = self.clone();
        if enabled {
            let start = next.off_since.take().expect("turning on while off");
            next.gaps.push((start.min(at), start.max(at)));
        } else {
            next.off_since = Some(at);
        }
        let tmp = dir.join("tracking.tmp");
        let mut file = File::create(&tmp)?;
        file.write_all(&serde_json::to_vec(&next)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, dir.join(FILE))?;
        *self = next;
        Ok(true)
    }
}

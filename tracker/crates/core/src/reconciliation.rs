//! Conservative, side-by-side heartbeat projection for local diagnostics.
//! This does not claim to be Hackatime's authoritative total; the remote
//! service may apply additional policy, deduplication, edits or corrections.
use serde::{Deserialize, Serialize};
use crate::{union, total_secs};

pub const HACKATIME_GAP_CAP_SECONDS: f64 = 120.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeartbeatComparison {
    pub raw_observed_human_seconds: f64,
    pub projected_heartbeat_seconds: f64,
    pub difference_seconds: f64,
    pub heartbeat_count: usize,
    pub warning: String,
}

/// The diagnostic counts capped nonnegative gaps in unique heartbeat times.
/// It never synthesizes or sends a heartbeat, and it does not use this number
/// to change the canonical human-time ledger.
pub fn compare_heartbeat_projection(
    human_intervals: &[(f64, f64)],
    heartbeats: &[f64],
) -> HeartbeatComparison {
    let human: Vec<_> = human_intervals.iter().copied().filter(|(s, e)| s.is_finite() && e.is_finite() && e > s).collect();
    let human_seconds = total_secs(&union(human));
    let mut times: Vec<_> = heartbeats.iter().copied().filter(|v| v.is_finite()).collect();
    times.sort_by(f64::total_cmp);
    times.dedup();
    let projected = times.windows(2)
        .map(|w| (w[1] - w[0]).min(HACKATIME_GAP_CAP_SECONDS).max(0.0))
        .sum();
    HeartbeatComparison {
        raw_observed_human_seconds: human_seconds,
        projected_heartbeat_seconds: projected,
        difference_seconds: projected - human_seconds,
        heartbeat_count: times.len(),
        warning: "Local capped-gap projection only; not an observed Hackatime server total.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gap_capping_can_overstate_two_separate_work_bursts() {
        let comparison = compare_heartbeat_projection(&[(0.0, 60.0), (600.0, 660.0)], &[0.0, 30.0, 60.0, 600.0, 630.0, 660.0]);
        assert_eq!(comparison.raw_observed_human_seconds, 120.0);
        assert_eq!(comparison.projected_heartbeat_seconds, 240.0);
        assert_eq!(comparison.difference_seconds, 120.0);
    }
    #[test]
    fn duplicate_or_nonfinite_heartbeats_do_not_add_time() {
        let a = compare_heartbeat_projection(&[(0.0, 10.0)], &[0.0, 5.0, 5.0, 10.0, f64::NAN]);
        assert_eq!(a.heartbeat_count, 3);
        assert_eq!(a.projected_heartbeat_seconds, 10.0);
    }
}

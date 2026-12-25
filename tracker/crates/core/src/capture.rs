//! From the desktop recorder's log to the media part of a submission packet. The recorder takes a picture every few
//! seconds and logs why there was none, so what footage covers is worked out here from times alone.
//!
//! The covering rule, `pictures_v1`: two pictures cover the time between them, half-open, when they follow each other in
//! one capture session with nothing logged in between and are at most one and a half picture intervals apart. A picture
//! never covers time before the first or after the last one of such a stretch, so a lone picture covers nothing.
//!
//! Nothing here reads a file or a picture, and nothing here changes counted time.
use serde::{Deserialize, Serialize};

use crate::evidence::{intersect, subtract, SourceRange};
use crate::submission::{CaptureGap, MediaFragment, Picture};

/// The covering rule a packet names. Another way to turn pictures into time gets another name.
pub const COVERAGE_RULE: &str = "pictures_v1";
/// The picture intervals the rule accepts. A longer one would let two pictures cover any length of time.
pub const INTERVALS_MS: std::ops::RangeInclusive<u32> = 1_000..=10_000;

/// Two pictures further apart than this do not cover the time between them. The recorder calls it `LATE_MS`.
pub fn longest_step_ms(frame_interval_ms: u32) -> i64 {
    i64::from(frame_interval_ms) * 3 / 2
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceKind {
    Screen,
    Window,
}

/// Why a stretch of a capture session has no footage, in the recorder's words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GapReason {
    Paused,
    /// Before the first picture, or between the last one and a pause or stop.
    Edge,
    /// Captured at the time, but deleted since.
    Dropped,
    Asleep,
    Stalled,
    Locked,
    Hidden,
    Blocked,
    NotResponding,
    ScreenMissing,
    Blank,
    Failed,
    Lost,
}

/// The recorder also logs the window's title and app. They are not read, so they cannot end up in a packet.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LogSurface {
    pub kind: SurfaceKind,
}

/// One entry of the recorder's log, as it reads after unsealing. `t` is milliseconds since the session began, on a clock
/// that keeps counting while the computer sleeps.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum LogEntry {
    Open { t: u64, version: u32, started_at: i64, surface: LogSurface },
    Frame { t: u64, n: u32, width: u32, height: u32 },
    Miss { t: u64, reason: GapReason },
    Pause { t: u64 },
    Resume { t: u64 },
    Stop { t: u64 },
}

impl LogEntry {
    fn t(&self) -> u64 {
        match self {
            LogEntry::Open { t, .. }
            | LogEntry::Frame { t, .. }
            | LogEntry::Miss { t, .. }
            | LogEntry::Pause { t }
            | LogEntry::Resume { t }
            | LogEntry::Stop { t } => *t,
        }
    }
}

/// A segment of the log. A picture whose file is gone or does not open must be a `Miss` with `Lost`, which is how the
/// recorder reads it back. A segment that cannot be read is left out or empty; its number tells that it is missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogSegment {
    pub seq: u32,
    pub entries: Vec<LogEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapturedPicture {
    /// The recorder's number for it, which finds the file. It does not go into a packet.
    pub n: u32,
    pub at_ms: i64,
    pub width: u32,
    pub height: u32,
}

/// What one capture session holds, in source time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    pub surface: SurfaceKind,
    pub frame_interval_ms: u32,
    /// Each is a run of two or more pictures that covers everything from its first to its last.
    pub stretches: Vec<Vec<CapturedPicture>>,
    pub gaps: Vec<(SourceRange, GapReason)>,
}

/// Names for one capture session in a packet. The recorder's own ids are local times, so the caller picks others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureSource {
    pub capture_session_id: String,
    pub device_id: String,
    pub surface_id: String,
}

/// Reads the log segments of one capture session, in order. Agrees with the recorder's own `coverage` on what was
/// captured. Give all wanted segments of a session at once: read apart, the step between two of them is lost.
pub fn read_log(segments: &[LogSegment], frame_interval_ms: u32) -> Result<Capture, &'static str> {
    if !INTERVALS_MS.contains(&frame_interval_ms) {
        return Err("unsupported picture interval");
    }
    if !segments.windows(2).all(|w| w[0].seq < w[1].seq) {
        return Err("log segments out of order");
    }
    let mut opened = None;
    for segment in segments.iter().filter(|s| !s.entries.is_empty()) {
        let LogEntry::Open { version, started_at, surface, .. } = &segment.entries[0] else {
            return Err("log segment has no beginning");
        };
        if *version != 1 {
            return Err("unknown log version");
        }
        if *opened.get_or_insert((*started_at, surface.kind)) != (*started_at, surface.kind) {
            return Err("log segments of different capture sessions");
        }
    }
    let (started_at, surface) = opened.ok_or("empty log")?;
    let source_time = |t: u64| i64::try_from(t).ok().and_then(|t| started_at.checked_add(t)).ok_or("invalid log time");

    let mut stretches = Vec::new();
    let mut stretch: Vec<CapturedPicture> = Vec::new();
    let mut gaps: Vec<(SourceRange, GapReason)> = Vec::new();
    let mut before: Option<(u32, &LogEntry)> = None;
    for segment in segments {
        for entry in &segment.entries {
            let dropped = before.is_some_and(|(seq, _)| segment.seq - seq > 1);
            // A segment goes on where the one before it left off, unless that one is gone.
            if let (Some((_, last)), LogEntry::Open { .. }, false) = (before, entry, dropped) {
                before = Some((segment.seq, last));
                continue;
            }
            let last = before.replace((segment.seq, entry)).map(|(_, last)| last);
            let picture = match *entry {
                LogEntry::Frame { t, n, width, height } => {
                    Some(CapturedPicture { n, at_ms: source_time(t)?, width, height })
                }
                _ => None,
            };
            let mut covered = false;
            if let Some(last) = last {
                let both_pictures = matches!((last, entry), (LogEntry::Frame { .. }, LogEntry::Frame { .. }));
                if both_pictures && !dropped && last.t() == entry.t() {
                    continue;
                }
                let step = SourceRange::new(source_time(last.t())?, source_time(entry.t())?);
                if let Some(step) = step {
                    let gap = match (last, entry) {
                        _ if dropped => Some(GapReason::Dropped),
                        (LogEntry::Pause { .. }, _) => Some(GapReason::Paused),
                        (LogEntry::Miss { reason, .. }, _) | (_, LogEntry::Miss { reason, .. }) => Some(*reason),
                        _ if step.end_ms - step.start_ms > longest_step_ms(frame_interval_ms) => {
                            Some(GapReason::Stalled)
                        }
                        _ if both_pictures => None,
                        _ => Some(GapReason::Edge),
                    };
                    covered = gap.is_none();
                    match (gap, gaps.last_mut()) {
                        (Some(gap), Some((range, reason))) if *reason == gap && range.end_ms == step.start_ms => {
                            range.end_ms = step.end_ms;
                        }
                        (Some(gap), _) => gaps.push((step, gap)),
                        (None, _) => {}
                    }
                }
            }
            if !covered {
                stretches.push(std::mem::take(&mut stretch));
            }
            stretch.extend(picture);
        }
    }
    stretches.push(stretch);
    stretches.retain(|s| s.len() > 1);

    // A picture asked for just before a segment began is logged after it, so a gap can reach into covered time.
    let covered: Vec<SourceRange> =
        stretches.iter().filter_map(|s| SourceRange::new(s[0].at_ms, s[s.len() - 1].at_ms)).collect();
    let gaps = gaps
        .into_iter()
        .flat_map(|(range, reason)| subtract(&[range], &covered).into_iter().map(move |range| (range, reason)))
        .collect();
    Ok(Capture { surface, frame_interval_ms, stretches, gaps })
}

impl Capture {
    /// The media fragments and gaps of this session inside `selection`. Pictures outside it are left out, also when that
    /// costs the time up to the next one. `digest_of` gives the digest of the edited picture, and nothing for one that is
    /// not sent (`submission::sent_pictures` says which) or while the packet is still a draft.
    pub fn manifest(
        &self,
        source: &CaptureSource,
        selection: &[SourceRange],
        mut digest_of: impl FnMut(&CapturedPicture) -> Option<String>,
    ) -> (Vec<MediaFragment>, Vec<CaptureGap>) {
        let mut fragments: Vec<MediaFragment> = Vec::new();
        for stretch in &self.stretches {
            for part in crate::evidence::normalize(selection) {
                let inside = stretch.iter().filter(|p| (part.start_ms..=part.end_ms).contains(&p.at_ms));
                let inside: Vec<&CapturedPicture> = inside.collect();
                if inside.len() < 2 {
                    continue;
                }
                fragments.push(MediaFragment {
                    fragment_id: format!("{}-{}", source.capture_session_id, fragments.len() + 1),
                    capture_session_id: source.capture_session_id.clone(),
                    device_id: source.device_id.clone(),
                    boot_id: None,
                    surface_id: source.surface_id.clone(),
                    surface_kind: self.surface,
                    clock_map_revision: None,
                    frame_interval_ms: self.frame_interval_ms,
                    pictures: inside
                        .into_iter()
                        .map(|p| Picture {
                            at_ms: p.at_ms,
                            width: p.width,
                            height: p.height,
                            derivative_digest: digest_of(p),
                        })
                        .collect(),
                });
            }
        }
        let gaps = self.gaps.iter().flat_map(|(range, reason)| {
            intersect(&[*range], selection).into_iter().map(|range| CaptureGap {
                capture_session_id: source.capture_session_id.clone(),
                range,
                reason: *reason,
            })
        });
        (fragments, gaps.collect())
    }
}

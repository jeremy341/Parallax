//! Whether a game, video or social window has been in front for a while, from the tracker's local log
//! (`window_kind` events, `tracker/docs/window-kinds.md`). It only reads, and only when the person turned the hint on
//! and the tracker notes window kinds.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use serde::Deserialize;

/// This much of the end of today's log is enough to say what is in front now.
const TAIL: u64 = 256 * 1024;

#[derive(Deserialize)]
struct Line {
    ts: f64,
    kind: String,
    category: Option<String>,
}

fn distracting(category: Option<&str>) -> bool {
    matches!(category, Some("game" | "video" | "social"))
}

/// Since when (unix seconds) such a window has been in front without a break, if one is in front now.
pub(crate) fn since(lines: &str) -> Option<f64> {
    let mut since: Option<f64> = None;
    // A change of window writes `focus` and then what it is for, both at the same time.
    let mut before: Option<(f64, Option<f64>)> = None;
    for line in lines.lines() {
        let Ok(line) = serde_json::from_str::<Line>(line) else {
            continue;
        };
        match line.kind.as_str() {
            "window_kind" => {
                let held = match before {
                    Some((at, held)) if at == line.ts => since.or(held),
                    _ => since,
                };
                since = distracting(line.category.as_deref()).then(|| held.unwrap_or(line.ts));
                before = None;
            }
            "focus" | "idle" | "start" | "pause" => {
                if since.is_some() {
                    before = Some((line.ts, since));
                }
                since = None;
            }
            _ => {}
        }
    }
    since
}

/// The end of the log of `date`, whole lines only.
fn tail(dir: &Path, date: chrono::NaiveDate) -> String {
    let mut bytes = Vec::new();
    let read = File::open(dir.join(format!("events-{date}.jsonl"))).and_then(|mut file| {
        let size = file.metadata()?.len();
        file.seek(SeekFrom::Start(size.saturating_sub(TAIL)))?;
        file.read_to_end(&mut bytes)?;
        Ok(size > TAIL)
    });
    let Ok(cut) = read else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    let start = if cut {
        text.find('\n').map_or(text.len(), |at| at + 1)
    } else {
        0
    };
    text[start..].to_string()
}

/// Seconds such a window has been in front, looking at today's log.
pub(crate) fn seconds(dir: &Path, now: chrono::DateTime<chrono::Local>) -> f64 {
    let lines = tail(dir, now.date_naive());
    since(&lines).map_or(0.0, |at| (now.timestamp() as f64 - at).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(lines: &[(&str, f64, Option<&str>)]) -> String {
        lines
            .iter()
            .map(|(kind, ts, category)| {
                let category = category.map_or(String::new(), |c| format!(",\"category\":\"{c}\""));
                format!("{{\"ts\":{ts},\"kind\":\"{kind}\"{category}}}\n")
            })
            .collect()
    }

    #[test]
    fn the_stretch_runs_across_changes_between_distracting_windows_only() {
        let game = log(&[("window_kind", 10.0, Some("game"))]);
        assert_eq!(since(&game), Some(10.0));
        let switched = log(&[
            ("window_kind", 10.0, Some("video")),
            ("focus", 20.0, None),
            ("window_kind", 20.0, Some("social")),
        ]);
        assert_eq!(since(&switched), Some(10.0));
        let left = log(&[("window_kind", 10.0, Some("video")), ("focus", 20.0, None)]);
        assert_eq!(since(&left), None);
        let back = log(&[
            ("window_kind", 10.0, Some("video")),
            ("focus", 20.0, None),
            ("window_kind", 30.0, Some("video")),
        ]);
        assert_eq!(since(&back), Some(30.0));
        for end in ["idle", "pause", "start"] {
            let ended = log(&[("window_kind", 10.0, Some("game")), (end, 15.0, None)]);
            assert_eq!(since(&ended), None, "{end}");
        }
        let other = log(&[
            ("window_kind", 10.0, Some("game")),
            ("window_kind", 12.0, Some("chat")),
        ]);
        assert_eq!(since(&other), None);
        assert_eq!(since("not json\n"), None);
    }
}

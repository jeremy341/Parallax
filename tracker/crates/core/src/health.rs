//! "Is my time being counted?": what this computer can tell about itself. The facts and the plain sentences about them
//! are made here, so `parallax doctor`, `parallax status` and the tracker's `/v1/health` say the same.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::{Days, Local, TimeZone};
use serde::{Deserialize, Serialize};

use crate::event::{Event, Kind};

/// When the tracker was running, kept on this computer only.
const ALIVE_FILE: &str = "alive.json";
/// Holds the time uploads began to fail, while they do.
const UPLOAD_FAILING_FILE: &str = "upload-failing";
/// How far back gaps and tools are looked for.
const LOOK_BACK_DAYS: u64 = 14;
/// A shorter stop, such as a restart for an update, is not worth saying.
const GAP_SECS: f64 = 5.0 * 60.0;
/// A clock this far off puts time on the wrong day or has uploads refused.
pub const CLOCK_SECS: f64 = 120.0;
/// Between writes of the running times.
const BEAT_EVERY_SECS: f64 = 60.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gap {
    pub from: f64,
    pub to: f64,
    /// Prompts agent logs show in the gap.
    pub prompts: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Heard {
    pub name: String,
    /// `agent` (its log was read) or `editor` (a plugin reported from it).
    pub kind: String,
    pub last: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Facts {
    /// This computer's clock minus the server's, where it was asked.
    pub clock_skew_secs: Option<f64>,
    pub gaps: Vec<Gap>,
    /// Home folders and drive roots that are taken as one project.
    pub wide_folders: Vec<String>,
    pub heard: Vec<Heard>,
    pub upload_error: Option<String>,
    pub upload_failing_since: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Problem {
    pub what: String,
    pub fix: String,
}

#[derive(Debug, Default)]
pub struct Alive {
    spans: Vec<(f64, f64)>,
    saved_at: f64,
}

impl Alive {
    pub fn load(dir: &Path) -> Alive {
        let spans = std::fs::read(dir.join(ALIVE_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Alive { spans, saved_at: 0.0 }
    }

    /// Notes that the tracker is running at `now`. A computer that slept leaves a gap, as a stopped tracker does.
    pub fn beat(&mut self, dir: &Path, now: f64) {
        match self.spans.last_mut() {
            Some((_, to)) if now >= *to && now - *to < GAP_SECS => *to = now,
            _ => self.spans.push((now, now)),
        }
        self.spans.retain(|(_, to)| now - to < (LOOK_BACK_DAYS + 1) as f64 * 86_400.0);
        if now - self.saved_at >= BEAT_EVERY_SECS {
            let bytes = serde_json::to_vec(&self.spans).unwrap_or_default();
            if crate::account::atomic_write_private(&dir.join(ALIVE_FILE), &bytes).is_ok() {
                self.saved_at = now;
            }
        }
    }
}

/// Keeps when uploads began to fail, across restarts. Called after every try.
pub fn note_upload(dir: &Path, failed: bool, now: f64) {
    let path = dir.join(UPLOAD_FAILING_FILE);
    if !failed {
        let _ = std::fs::remove_file(path);
    } else if !path.exists() {
        let _ = crate::account::atomic_write_private(&path, format!("{now}").as_bytes());
    }
}

fn gaps(spans: &[(f64, f64)], prompts: &[f64], now: f64) -> Vec<Gap> {
    let mut ends: Vec<(f64, f64)> = spans.windows(2).map(|w| (w[0].1, w[1].0)).collect();
    // Stopped, and not started again.
    ends.extend(spans.last().map(|last| (last.1, now)));
    ends.into_iter()
        .filter(|(from, to)| to - from >= GAP_SECS)
        .map(|(from, to)| Gap { from, to, prompts: prompts.iter().filter(|&&at| at > from && at < to).count() })
        .filter(|gap| gap.prompts > 0)
        .collect()
}

fn heard(events: &[Event]) -> Vec<Heard> {
    let mut last: BTreeMap<(&str, &str), f64> = BTreeMap::new();
    for e in events {
        let editor = match &e.kind {
            Kind::Heartbeat { editor: Some(editor), .. } | Kind::ToolRun { editor: Some(editor), .. } => Some(editor.as_str()),
            _ => None,
        };
        let from = editor.map(|name| ("editor", name)).or_else(|| e.harness.as_deref().map(|name| ("agent", name)));
        if let Some(from) = from {
            let at = last.entry(from).or_default();
            *at = at.max(e.ts);
        }
    }
    let mut out: Vec<Heard> =
        last.into_iter().map(|((kind, name), last)| Heard { name: name.to_string(), kind: kind.to_string(), last }).collect();
    out.sort_by(|a, b| b.last.total_cmp(&a.last));
    out
}

/// Roots that are the home folder or a whole drive, and home or its drive under git.
fn wide_folders(dir: &Path, home: Option<&Path>) -> Vec<String> {
    let known: std::collections::HashMap<PathBuf, serde::de::IgnoredAny> = std::fs::read(dir.join("project-ids.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let mut wide: Vec<PathBuf> = known.into_keys().filter(|root| root.parent().is_none() || Some(root.as_path()) == home).collect();
    wide.extend(home.into_iter().flat_map(Path::ancestors).filter(|a| a.join(".git").exists()).map(Path::to_path_buf));
    let mut out: Vec<String> = wide.iter().map(|p| p.display().to_string()).collect();
    out.sort();
    out.dedup();
    out
}

/// What the logs and files in `dir` show. The clock and the upload error are the caller's to add.
pub fn from_log(dir: &Path, now: f64) -> Facts {
    let today = Local::now().date_naive();
    let events: Vec<Event> = (0..=LOOK_BACK_DAYS)
        .rev()
        .filter_map(|back| crate::day::journal(dir, today - Days::new(back)).ok())
        .flatten()
        .collect();
    let prompts: Vec<f64> = events.iter().filter(|e| matches!(e.kind, Kind::Prompt { .. })).map(|e| e.ts).collect();
    Facts {
        clock_skew_secs: None,
        gaps: gaps(&Alive::load(dir).spans, &prompts, now),
        wide_folders: wide_folders(dir, dirs::home_dir().as_deref()),
        heard: heard(&events),
        upload_error: None,
        upload_failing_since: std::fs::read_to_string(dir.join(UPLOAD_FAILING_FILE)).ok().and_then(|t| t.trim().parse().ok()),
    }
}

/// `at` as the person's clock shows it, with the day when it is not today.
pub fn when(at: f64) -> String {
    let Some(at) = Local.timestamp_opt(at as i64, 0).single() else { return "?".into() };
    let today = at.date_naive() == Local::now().date_naive();
    at.format(if today { "today %H:%M" } else { "%a %d %b %H:%M" }).to_string()
}

pub fn problems(facts: &Facts) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut add = |what: String, fix: &str| out.push(Problem { what, fix: fix.to_string() });
    if let Some(skew) = facts.clock_skew_secs.filter(|s| s.abs() >= CLOCK_SECS) {
        let way = if skew > 0.0 { "ahead of" } else { "behind" };
        add(
            format!("This computer's clock is {} minutes {way} the server's.", (skew.abs() / 60.0).round()),
            "Turn on automatic date and time in the system settings.",
        );
    }
    for gap in &facts.gaps {
        add(
            format!(
                "The tracker was not running from {} to {}, and agent logs show {} prompt{} then.",
                when(gap.from),
                when(gap.to),
                gap.prompts,
                if gap.prompts == 1 { "" } else { "s" }
            ),
            "Your typing and windows were not seen then. Leave parallaxd running; parallax install starts it when you sign in.",
        );
    }
    for folder in &facts.wide_folders {
        add(
            format!("{folder} is a whole home folder or drive, which cannot tell your projects apart."),
            "Keep each project in its own folder with its own git repository.",
        );
    }
    if facts.upload_error.is_some() || facts.upload_failing_since.is_some() {
        let since = facts.upload_failing_since.map_or_else(String::new, |at| format!(" since {}", when(at)));
        let why = facts.upload_error.as_deref().map_or_else(String::new, |e| format!(": {e}"));
        add(
            format!("Uploads are failing{since}{why}."),
            "Your time is kept on this computer and sent later. Check your connection; if you were signed out, run parallax login.",
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("parallax-health-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_stop_counts_only_with_prompts_in_it() {
        let spans = [(0.0, 1000.0), (1100.0, 2000.0), (5000.0, 6000.0), (9000.0, 9500.0)];
        let found = gaps(&spans, &[1050.0, 3000.0, 4000.0, 9999.0], 10_000.0);
        assert_eq!(found, [Gap { from: 2000.0, to: 5000.0, prompts: 2 }, Gap { from: 9500.0, to: 10_000.0, prompts: 1 }]);
        assert!(gaps(&[], &[1.0], 10_000.0).is_empty(), "nothing is known before the first run");
    }

    #[test]
    fn running_times_join_up_and_break_over_a_stop() {
        let dir = dir("alive");
        let mut alive = Alive::load(&dir);
        for at in [1000.0, 1010.0, 1100.0, 2000.0, 2070.0] {
            alive.beat(&dir, at);
        }
        assert_eq!(alive.spans, [(1000.0, 1100.0), (2000.0, 2070.0)]);
        assert_eq!(Alive::load(&dir).spans, alive.spans);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn uploads_failing_keeps_the_first_time_until_one_works() {
        let dir = dir("upload");
        note_upload(&dir, true, 100.0);
        note_upload(&dir, true, 200.0);
        assert_eq!(from_log(&dir, 300.0).upload_failing_since, Some(100.0));
        note_upload(&dir, false, 400.0);
        assert_eq!(from_log(&dir, 500.0).upload_failing_since, None);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_home_folder_taken_as_a_project_is_named() {
        let base = dir("wide");
        let home = base.join("home");
        std::fs::create_dir_all(home.join(".git")).unwrap();
        std::fs::write(
            base.join("project-ids.json"),
            serde_json::json!({ base.join("home").join("game").to_string_lossy(): { "id": "game", "at": 1.0 } }).to_string(),
        )
        .unwrap();
        assert_eq!(wide_folders(&base, Some(&home)), [home.display().to_string()]);
        std::fs::remove_dir_all(base).ok();
    }

    #[test]
    fn each_tool_is_heard_when_it_last_spoke() {
        let beat = |ts| {
            let kind = Kind::Heartbeat {
                at: ts,
                editor: Some("vscode".into()),
                language: None,
                category: None,
                path: None,
                write: false,
                ai_lines: None,
                human_lines: None,
            };
            Event::new(ts, None, kind)
        };
        let mut prompt = Event::new(15.0, None, Kind::AgentStart { session: "s".into() });
        prompt.harness = Some("codex".into());
        let found = heard(&[beat(10.0), prompt, beat(20.0)]);
        let found: Vec<(&str, &str, f64)> = found.iter().map(|h| (h.name.as_str(), h.kind.as_str(), h.last)).collect();
        assert_eq!(found, [("vscode", "editor", 20.0), ("codex", "agent", 15.0)]);
    }

    #[test]
    fn the_sentences_say_what_and_what_to_do() {
        let facts = Facts { clock_skew_secs: Some(-600.0), upload_error: Some("server answered 503".into()), ..Facts::default() };
        let said = problems(&facts);
        assert_eq!(said[0].what, "This computer's clock is 10 minutes behind the server's.");
        assert_eq!(said[1].what, "Uploads are failing: server answered 503.");
        assert!(problems(&Facts { clock_skew_secs: Some(30.0), ..Facts::default() }).is_empty());
    }
}

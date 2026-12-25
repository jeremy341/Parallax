//! Signs of project work, read from the log the tracker already keeps on this computer. It says which project an event
//! belongs to, never what was typed. Nothing is written to it, and without it no session is recognized.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::names::children;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signal {
    pub project: String,
    /// Unix milliseconds
    pub at_ms: i64,
}

#[derive(Deserialize)]
struct Line {
    ts: f64,
    kind: String,
    project: Option<String>,
    via: Option<String>,
}

pub struct Reader {
    dir: PathBuf,
    /// The log being read and how far.
    at: Option<(PathBuf, u64)>,
    /// The tracker says nobody is at the computer. Agents go on working then, and nobody is to be recorded.
    away: bool,
    /// The project of the window in front, as far as the tracker knows it.
    in_front: Option<String>,
}

impl Reader {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            at: None,
            away: false,
            in_front: None,
        }
    }

    /// What is new in the log and not older than `since_ms`.
    pub fn poll(&mut self, since_ms: i64) -> Vec<Signal> {
        let mut signals = Vec::new();
        let days = self.days();
        // The first time, the day before as well: midnight may just have passed.
        let from = match &self.at {
            Some((path, _)) => days.iter().position(|day| day == path),
            None => None,
        };
        let from = from.unwrap_or(days.len().saturating_sub(2));
        for day in &days[from..] {
            let start = match &self.at {
                Some((path, read)) if path == day => *read,
                _ => 0,
            };
            let (text, end) = read_lines(day, start);
            signals.extend(text.lines().filter_map(|line| self.signal(line)));
            self.at = Some((day.clone(), end));
        }
        signals.retain(|signal| signal.at_ms >= since_ms);
        signals
    }

    fn days(&self) -> Vec<PathBuf> {
        let files = children(&self.dir).into_iter();
        let mut days: Vec<PathBuf> = files
            .filter(|(name, _)| name.starts_with("events-") && name.ends_with(".jsonl"))
            .map(|(_, path)| path)
            .collect();
        days.sort_unstable();
        days
    }

    fn signal(&mut self, line: &str) -> Option<Signal> {
        // Most lines are these, and they say nothing about a person.
        if line.contains("\"ai_heartbeat\"") {
            return None;
        }
        let line: Line = serde_json::from_str(line).ok()?;
        match line.kind.as_str() {
            "idle" => self.away = true,
            "present" | "prompt" | "answered" => self.away = false,
            _ => {}
        }
        let project = match line.kind.as_str() {
            "focus" => {
                self.in_front.clone_from(&line.project);
                line.project
            }
            // Quiet reading: nothing happens in the project, but it is in front and somebody is there.
            "present" => self.in_front.clone(),
            // A commit that arrived from elsewhere is not work done here.
            "commit" => line
                .project
                .filter(|_| line.via.as_deref() != Some("arrived")),
            "prompt" | "answered" | "agent_start" | "reply_done" | "agent_edit" | "file_save"
            | "heartbeat" => line.project,
            _ => None,
        }?;
        (!self.away).then_some(Signal {
            project,
            at_ms: (line.ts * 1000.0) as i64,
        })
    }
}

/// The whole lines after `start`, and where they end. A line still being written waits for the next time.
fn read_lines(path: &Path, start: u64) -> (String, u64) {
    let size = fs::metadata(path).map_or(0, |file| file.len());
    if size == start {
        return (String::new(), start);
    }
    // Shorter than before: it was cut or replaced, so what was read no longer says where to go on.
    let start = if size < start { 0 } else { start };
    let mut bytes = Vec::new();
    let read = File::open(path).and_then(|mut file| {
        file.seek(SeekFrom::Start(start))?;
        file.read_to_end(&mut bytes)
    });
    if read.is_err() {
        return (String::new(), start);
    }
    let whole = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    let text = String::from_utf8_lossy(&bytes[..whole]).into_owned();
    (text, start + whole as u64)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    struct Folder(PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    impl Folder {
        fn new(name: &str) -> Self {
            let id = std::process::id();
            let dir = std::env::temp_dir().join(format!("parallax-signals-{name}-{id}"));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn add(&self, day: &str, text: &str) {
            let path = self.0.join(format!("events-{day}.jsonl"));
            let mut file = File::options()
                .create(true)
                .append(true)
                .open(path)
                .unwrap();
            file.write_all(text.as_bytes()).unwrap();
        }
    }

    fn line(ts: u32, kind: &str, project: Option<&str>) -> String {
        let project = project.map_or(String::new(), |p| format!(",\"project\":\"{p}\""));
        format!("{{\"v\":1,\"ts\":{ts}.5{project},\"kind\":\"{kind}\",\"hash\":\"x\"}}\n")
    }

    fn times(signals: &[Signal]) -> Vec<i64> {
        signals.iter().map(|s| s.at_ms / 1000).collect()
    }

    #[test]
    fn new_lines_are_read_once_and_an_unfinished_one_waits() {
        let folder = Folder::new("tail");
        let mut reader = Reader::new(folder.0.clone());
        assert!(reader.poll(0).is_empty());
        folder.add("2026-12-22", &line(10, "file_save", Some("a")));
        folder.add("2026-12-23", &line(20, "prompt", Some("a")));
        let next = line(30, "commit", Some("b"));
        folder.add("2026-12-23", &next[..20]);
        assert_eq!(times(&reader.poll(0)), [10, 20]);
        assert!(reader.poll(0).is_empty());
        folder.add("2026-12-23", &next[20..]);
        folder.add("2026-12-24", &line(40, "file_save", Some("c")));
        let signals = reader.poll(0);
        assert_eq!(times(&signals), [30, 40]);
        assert_eq!(signals[1].project, "c");
        assert_eq!(signals[1].at_ms, 40_500);
    }

    #[test]
    fn old_events_and_events_without_a_project_say_nothing() {
        let folder = Folder::new("old");
        folder.add("2026-12-23", &line(10, "file_save", Some("a")));
        folder.add("2026-12-23", &line(90, "file_save", None));
        folder.add("2026-12-23", &line(91, "ai_heartbeat", Some("a")));
        folder.add("2026-12-23", "not json\n");
        let arrived =
            line(92, "commit", Some("a")).replace("\"hash\"", "\"via\":\"arrived\",\"hash\"");
        folder.add("2026-12-23", &arrived);
        folder.add("2026-12-23", &line(93, "commit", Some("a")));
        assert_eq!(times(&Reader::new(folder.0.clone()).poll(60_000)), [93]);
    }

    #[test]
    fn an_agent_working_while_nobody_is_there_is_no_session() {
        let folder = Folder::new("away");
        for (ts, kind) in [
            (1, "file_save"),
            (2, "idle"),
            (3, "agent_edit"),
            (4, "reply_done"),
        ] {
            folder.add("2026-12-23", &line(ts, kind, Some("a")));
        }
        folder.add("2026-12-23", &line(5, "present", None));
        folder.add("2026-12-23", &line(6, "agent_edit", Some("a")));
        assert_eq!(times(&Reader::new(folder.0.clone()).poll(0)), [1, 6]);
    }

    #[test]
    fn quiet_reading_goes_on_as_long_as_the_project_is_in_front() {
        let folder = Folder::new("reading");
        folder.add("2026-12-23", &line(1, "focus", Some("a")));
        folder.add("2026-12-23", &line(60, "present", None));
        folder.add("2026-12-23", &line(70, "focus", None));
        folder.add("2026-12-23", &line(120, "present", None));
        assert_eq!(times(&Reader::new(folder.0.clone()).poll(0)), [1, 60]);
    }
}

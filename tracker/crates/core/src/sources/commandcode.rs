use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use super::snapshot::{now, Snapshots, Turn};
use super::{Found, Source};
use crate::{prompt_shape, prompt_stats};

const MAX_FILE: u64 = 64 * 1024 * 1024;

pub fn default_root() -> PathBuf {
    dirs::home_dir().map(|h| h.join(".commandcode")).unwrap_or_default()
}

fn time(v: Option<&Value>) -> Option<f64> {
    let d = chrono::DateTime::parse_from_rfc3339(v?.as_str()?).ok()?;
    Some(d.timestamp_millis() as f64 / 1000.0)
}

// projects/<folder>/<session>.jsonl: a `session` line gives the folder the session ran in, then one `message` line per message.
// Only the messages the person sent count: their `message.meta.source` is `user`. Other user messages in the sample carry no
// source and look like injected notes, so they are left out. Assistant and tool records are not in the sample this was built
// from, so this reader gives prompts only and no edits.
fn prompts(text: &str) -> (Option<PathBuf>, Vec<Turn>) {
    let mut cwd = None;
    let mut turns = Vec::new();
    for line in text.lines() {
        let Ok(e) = serde_json::from_str::<Value>(line) else { continue };
        match e.get("type").and_then(Value::as_str) {
            Some("session") => {
                if cwd.is_none() {
                    cwd = e.get("cwd").and_then(Value::as_str).filter(|c| !c.is_empty()).map(PathBuf::from);
                }
            }
            Some("message") => {
                let m = e.get("message").unwrap_or(&Value::Null);
                if m.get("role").and_then(Value::as_str) != Some("user") {
                    continue;
                }
                if m.pointer("/meta/source").and_then(Value::as_str) != Some("user") {
                    continue;
                }
                let Some(ts) = time(e.get("timestamp")) else { continue };
                let parts: Vec<&str> = m
                    .get("content")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter(|p| p.get("type").and_then(Value::as_str) == Some("text"))
                    .filter_map(|p| p.get("text").and_then(Value::as_str))
                    .collect();
                let prompt = parts.join("\n");
                let (words, pasted) = prompt_stats(&prompt);
                if words == 0 {
                    continue;
                }
                turns.push(Turn { ts, words, pasted, shape: Some(prompt_shape(&prompt)), ..Turn::default() });
            }
            _ => {}
        }
    }
    (cwd, turns)
}

pub struct CommandCode {
    root: PathBuf,
    snaps: Snapshots,
}

impl CommandCode {
    pub fn new(root: PathBuf) -> CommandCode {
        CommandCode { root, snaps: Snapshots::default() }
    }

    // projects/<folder>/<session>.jsonl; the `.checkpoints.jsonl` files beside them are not sessions.
    fn files(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for folder in fs::read_dir(self.root.join("projects")).into_iter().flatten().flatten() {
            for e in fs::read_dir(folder.path()).into_iter().flatten().flatten() {
                let p = e.path();
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if p.is_file() && name.ends_with(".jsonl") && !name.ends_with(".checkpoints.jsonl") {
                    out.push(p);
                }
            }
        }
        out
    }
}

impl Source for CommandCode {
    fn name(&self) -> &'static str {
        "command_code"
    }

    fn harness(&self) -> &'static str {
        "command-code"
    }

    fn poll(&mut self) -> Vec<Found> {
        let started = now();
        let mut out = Vec::new();
        for path in self.snaps.changed(self.files()) {
            if fs::metadata(&path).map_or(true, |m| m.len() > MAX_FILE) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else { continue };
            let session = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let (cwd, turns) = prompts(&text);
            drop(text);
            self.snaps.emit(&session, cwd.as_deref(), &turns, &mut out);
        }
        self.snaps.finish(started);
        out.sort_by(|a, b| a.ts.total_cmp(&b.ts));
        out
    }

    fn state(&self) -> Value {
        self.snaps.state()
    }

    fn restore(&mut self, state: &Value) {
        self.snaps.restore(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Kind;
    use std::path::Path;

    const FIXTURE: &str = include_str!("../../tests/fixtures/commandcode/session.jsonl");

    fn iso(t: f64) -> String {
        chrono::DateTime::from_timestamp_millis((t * 1000.0) as i64).unwrap().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
    }

    #[test]
    fn fixture_has_one_prompt_and_no_edit_records() {
        let (cwd, turns) = prompts(FIXTURE);
        assert_eq!(cwd.as_deref(), Some(Path::new("/home/dev/demo")));
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].words, 7);
        assert_eq!(turns[0].ts, 1786990068.032);
        assert_eq!(turns[0].done, None);
    }

    #[test]
    fn reads_a_session_file_written_after_the_first_poll() {
        let dir = std::env::temp_dir().join(format!("parallax-commandcode-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let folder = dir.join("projects/demo");
        fs::create_dir_all(&folder).unwrap();
        let mut src = CommandCode::new(dir.clone());
        assert!(src.poll().is_empty());

        let t = now() + 1.0;
        let text = FIXTURE.replace("2026-08-17T18:07:48.032Z", &iso(t)).replace("2026-08-17T18:07:48.033Z", &iso(t + 0.001));
        fs::write(folder.join("sess-fixture-1.jsonl"), text).unwrap();
        fs::write(folder.join("sess-fixture-1.checkpoints.jsonl"), "{}\n").unwrap();
        let out = src.poll();
        assert_eq!(out.len(), 1, "{out:?}");
        assert!(matches!(&out[0].kind, Kind::Prompt { words: 7, session, .. } if session == "sess-fixture-1"));
        assert_eq!(out[0].cwd.as_deref(), Some(Path::new("/home/dev/demo")));
        assert!(src.poll().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}

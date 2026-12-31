//! Qoder CLI. Format: real transcripts from versions 1.1.105 to 1.2.1, and the installed qodercli 1.1.106 bundle for what
//! writes `interactive`. It keeps Claude Code's transcript shape in ~/.qoder/projects, so each line is made to read as a
//! Claude Code line and the Claude reader does the rest.
//!
//! A person's prompt is marked `origin.kind: human` and carries what was typed in `humanInput`. A `-p` run is marked
//! the same, and only Qoder's debug log (`interactive: false`) tells it apart; without that log it counts.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::t3code::wakes_thread;

const WRAPPERS: [&str; 3] = ["t3_code_instructions", "runtime_info", "pull_request_linking"];
// The log says how the CLI was started near its beginning.
const LOG_LINES: usize = 200;
const CHANGED_LINES: usize = 100_000;

pub fn default_root() -> PathBuf {
    std::env::var_os("QODER_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|h| h.join(".qoder")))
        .unwrap_or_default()
}

// What was typed, out of what T3 Code sends around it: its own blocks, then the message inside `<user_request>`.
fn unwrapped(mut text: &str) -> (&str, bool) {
    let mut wrapped = false;
    'next: loop {
        text = text.trim_start();
        for tag in WRAPPERS {
            if let Some(rest) = text.strip_prefix('<').and_then(|t| t.strip_prefix(tag)).and_then(|t| t.strip_prefix('>')) {
                if let Some((_, after)) = rest.split_once(&format!("</{tag}>")) {
                    (text, wrapped) = (after, true);
                    continue 'next;
                }
            }
        }
        if let Some(inner) = text.strip_prefix("<user_request>").filter(|_| wrapped).and_then(|r| r.rsplit_once("</user_request>")) {
            text = inner.0.trim();
        }
        return (text, wrapped);
    }
}

fn text_of(content: &Value) -> Option<String> {
    match content {
        Value::String(s) => Some(s.clone()),
        Value::Array(blocks) => Some(blocks.iter().filter_map(|b| b.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n")),
        _ => None,
    }
}

pub(super) struct Adapter {
    root: PathBuf,
    headless: HashMap<String, bool>,
}

impl Adapter {
    pub fn new(root: PathBuf) -> Adapter {
        Adapter { root, headless: HashMap::new() }
    }

    fn headless(&mut self, transcript: &Path, session: &str) -> bool {
        if let Some(&h) = self.headless.get(session) {
            return h;
        }
        let Some(project) = transcript.parent().and_then(Path::file_name) else { return false };
        let dir = self.root.join("logs/sessions").join(project).join(session).join("segments");
        let h = std::fs::read_dir(dir).into_iter().flatten().flatten().any(|segment| {
            let Ok(f) = File::open(segment.path()) else { return false };
            BufReader::new(f).lines().take(LOG_LINES).map_while(Result::ok).any(|l| {
                l.contains("session.config.loaded")
                    && serde_json::from_str::<Value>(&l).is_ok_and(|v| v.pointer("/data/interactive") == Some(&json!(false)))
            })
        });
        self.headless.insert(session.to_string(), h);
        h
    }

    pub fn line(&mut self, transcript: &Path, e: &mut Value) {
        // Edit results give the path and a unified diff under other names.
        if let Some(r) = e.get_mut("toolUseResult").and_then(Value::as_object_mut) {
            if let (Some(path), Some(diff)) = (r.get("file_path").cloned(), r.get("diff").and_then(Value::as_str)) {
                let lines: Vec<String> =
                    diff.lines().skip_while(|l| !l.starts_with("@@")).filter(|l| l.starts_with(['+', '-'])).take(CHANGED_LINES).map(|l| l[..1].to_string()).collect();
                r.insert("structuredPatch".into(), json!([{ "lines": lines }]));
                r.insert("filePath".into(), path);
            }
        }
        match e.get("type").and_then(Value::as_str) {
            Some("user") => self.user(transcript, e),
            // A prompt sent while the agent worked.
            Some("attachment") if e.pointer("/attachment/origin/kind").and_then(Value::as_str) == Some("human") => {
                let Some(text) = e.pointer("/attachment/prompt").and_then(text_of) else { return };
                let (typed, wrapped) = unwrapped(&text);
                if typed.starts_with("[T3 Code:") {
                    e["attachment"]["origin"]["kind"] = json!("agent");
                    return;
                }
                if wrapped {
                    e["entrypoint"] = json!("t3-code");
                }
                e["attachment"]["prompt"] = json!(typed);
            }
            _ => {}
        }
    }

    fn user(&mut self, transcript: &Path, e: &mut Value) {
        let Some(content) = e.pointer("/message/content") else { return };
        if content.as_array().is_some_and(|b| b.iter().any(|b| b.get("type").and_then(Value::as_str) == Some("tool_result"))) {
            return;
        }
        match e.pointer("/origin/kind").and_then(Value::as_str) {
            // Wakes the agent for a turn nobody typed.
            Some("task-notification") => {
                e["message"]["content"] = json!("<task-notification>");
                e["isMeta"] = json!(true);
                return;
            }
            Some("human") => {}
            _ => {
                // The interrupt notice has no origin; everything else without a person's mark is Qoder's own.
                if !text_of(content).is_some_and(|t| t.starts_with("[Request interrupted by user")) {
                    e["isMeta"] = json!(true);
                }
                return;
            }
        }
        let typed = e.pointer("/humanInput/text").and_then(Value::as_str).map(str::to_string).or_else(|| text_of(content)).unwrap_or_default();
        let (typed, wrapped) = unwrapped(&typed);
        let typed = typed.to_string();
        let session = e.get("sessionId").and_then(Value::as_str).unwrap_or_default().to_string();
        let shell = e.pointer("/humanInput/mode").and_then(Value::as_str) == Some("bash");
        let agent = e.get("isDelegatedTask").and_then(Value::as_bool) == Some(true) || typed.starts_with("[T3 Code:");
        if shell || agent || (!wrapped && self.headless(transcript, &session)) {
            e["isMeta"] = json!(true);
            return;
        }
        // T3 Code's own store then says whether a person sent it.
        if wrapped {
            e["entrypoint"] = json!("t3-code");
        }
        // T3 Code keeps no message for the prompt it wakes a thread with.
        if wakes_thread(&typed) {
            e["message"]["content"] = json!("<task-notification>");
            e["isMeta"] = json!(true);
            return;
        }
        e["message"]["content"] = json!(typed);
    }
}

#[cfg(test)]
mod tests {
    use super::super::claude::Claude;
    use super::super::Source;
    use super::*;
    use crate::event::Kind;

    // Made up, in the shape of Qoder CLI 1.1.105 to 1.2.1 transcripts.
    const FIXTURE: &str = include_str!("../../tests/fixtures/qoder/session.jsonl");

    #[test]
    fn only_a_persons_prompts_count_and_edits_are_traced() {
        let dir = std::env::temp_dir().join(format!("parallax-qoder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let project = dir.join("projects/-w-p");
        std::fs::create_dir_all(&project).unwrap();
        let mut src = Claude::qoder(dir.clone());
        assert!(src.poll().is_empty());
        let lines: Vec<&str> = FIXTURE.lines().collect();
        let file = project.join("s1.jsonl");
        // Half a line is left for the next poll.
        std::fs::write(&file, format!("{}\n{}", lines[..3].join("\n"), &lines[3][..20])).unwrap();
        let mut out = src.poll();
        assert_eq!(out.iter().map(|f| f.kind.name()).collect::<Vec<_>>(), ["prompt", "agent_start", "agent_edit"]);
        let mut again = Claude::qoder(dir.clone());
        again.restore(&src.state());
        std::fs::write(&file, lines.join("\n") + "\n").unwrap();
        out.extend(again.poll());
        assert_eq!(again.harness(), "qoder");
        let names: Vec<&str> = out.iter().map(|f| f.kind.name()).collect();
        assert_eq!(names, ["prompt", "agent_start", "agent_edit", "reply_done", "prompt"]);
        assert!(matches!(&out[0].kind, Kind::Prompt { words: 7, .. }), "{:?}", out[0].kind);
        assert!(matches!(&out[2].kind, Kind::AgentEdit { added: 2, removed: 1, path, .. } if path == "/w/p/a.rs"));
        assert!(matches!(&out[3].kind, Kind::ReplyDone { reply_words: 4, tools: 1, files_changed: 1, model: Some(m), .. } if m == "gfmodel"));
        assert!(matches!(&out[4].kind, Kind::Prompt { words: 3, .. }), "{:?}", out[4].kind);

        // A run Qoder's log calls not interactive.
        let log = dir.join("logs/sessions/-w-p/s2/segments");
        std::fs::create_dir_all(&log).unwrap();
        std::fs::write(log.join("a.jsonl"), "{\"type\":\"session.config.loaded\",\"data\":{\"interactive\":false}}\n").unwrap();
        std::fs::write(project.join("s2.jsonl"), format!("{}\n", lines[0].replace("\"s1\"", "\"s2\"").replace("\"u1\"", "\"u9\""))).unwrap();
        assert!(again.poll().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn t3_wrappers_are_not_what_was_typed() {
        assert_eq!(unwrapped("<t3_code_instructions>a</t3_code_instructions>\n<runtime_info>b</runtime_info>\n\nfix it"), ("fix it", true));
        assert_eq!(unwrapped("<t3_code_instructions>a</t3_code_instructions>\n<user_request>\nfix it\n</user_request>\n<runtime_info>b</runtime_info>"), ("fix it", true));
        assert_eq!(unwrapped("fix <runtime_info>"), ("fix <runtime_info>", false));
        assert_eq!(unwrapped("<runtime_info>never closed"), ("<runtime_info>never closed", false));
    }
}

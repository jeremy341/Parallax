//! Token counts from Grok Build. Format: xai-org/grok-build 2bdd1d6a, crates/codegen/xai-grok-shell/src/extensions/
//! notification.rs (`TurnCompleted`, `PromptUsage`) and xai-chat-state/src/usage.rs. Untested with a real session.
//!
//! A `turn_completed` line in a session's updates.jsonl holds that prompt's usage per model. Its input counts cache
//! reads and writes too, and its output counts reasoning. A subagent's usage is already in its parent's turn.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{keep, tail_since, Counts, Reader, Use};
use crate::sources::Tail;
use crate::stat;

fn skip(p: &Path) -> bool {
    p.file_name().is_none_or(|n| n != "updates.jsonl")
}

struct Session {
    cwd: Option<PathBuf>,
    subagent: bool,
}

impl Session {
    fn of(log: &Path) -> Session {
        let meta = log
            .parent()
            .and_then(|d| std::fs::read_to_string(d.join("summary.json")).ok())
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .unwrap_or_default();
        Session {
            cwd: meta.pointer("/info/cwd").and_then(Value::as_str).map(PathBuf::from),
            subagent: meta.get("session_kind").and_then(Value::as_str) == Some("subagent"),
        }
    }
}

fn uses(e: &Value, session: &Session, since: f64, out: &mut Vec<Use>) {
    let Some(update) = e.pointer("/params/update") else { return };
    if session.subagent || update.get("sessionUpdate").and_then(Value::as_str) != Some("turn_completed") {
        return;
    }
    let (Some(ts), Some(prompt)) = (e.get("timestamp").and_then(Value::as_f64), update.get("prompt_id").and_then(Value::as_str)) else { return };
    for (model, u) in update.pointer("/usage/modelUsage").and_then(Value::as_object).into_iter().flatten() {
        let count = |k: &str| u.get(k).and_then(Value::as_u64).unwrap_or(0);
        let (read, write) = (count("cachedReadTokens"), count("cacheCreationTokens"));
        let input = count("inputTokens").saturating_sub(read).saturating_sub(write);
        let n = Counts { input, output: count("outputTokens"), cache_read: read, cache_write: write };
        // A fork carries its parent's lines: the same turn with the same counts is one.
        let key = format!("{prompt}\0{model}\0{input}\0{}", n.output);
        out.extend(keep(Use { ts, harness: "grok-build".into(), model: model.clone(), cwd: session.cwd.clone(), key, n }, since));
    }
}

pub struct Grok {
    root: PathBuf,
    tail: Option<Tail>,
    sessions: HashMap<PathBuf, Session>,
}

impl Grok {
    pub fn new(root: PathBuf) -> Grok {
        Grok { root, tail: None, sessions: HashMap::new() }
    }
}

impl Reader for Grok {
    fn read(&mut self, since: f64) -> Vec<Use> {
        let root = &self.root;
        let tail = self.tail.get_or_insert_with(|| tail_since(Tail::new(vec![root.join("sessions")], "jsonl", skip), since));
        let mut out = Vec::new();
        let sessions = &mut self.sessions;
        tail.poll(|path, line| {
            // Most lines are chunks of a reply.
            if !line.contains("turn_completed") {
                return;
            }
            if let Ok(e) = serde_json::from_str::<Value>(line) {
                uses(&e, sessions.entry(path.to_path_buf()).or_insert_with(|| Session::of(path)), since, &mut out);
            }
        });
        self.sessions.retain(|p, _| tail.lists(p) || stat::exists(p));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing;
    use super::*;

    // Made up, in the shape of what xai-org/grok-build 2bdd1d6a writes.
    fn turn(prompt: &str) -> String {
        format!(
            r#"{{"timestamp":1798707600,"method":"_x.ai/session/update","params":{{"sessionId":"s","update":{{"sessionUpdate":"turn_completed","prompt_id":"{prompt}","stop_reason":"end_turn","agent_result":"what was said","usage":{{"inputTokens":100,"outputTokens":20,"totalTokens":120,"cachedReadTokens":60,"cacheCreationTokens":10,"reasoningTokens":5,"modelUsage":{{"grok-x":{{"inputTokens":100,"outputTokens":20,"totalTokens":120,"cachedReadTokens":60,"cacheCreationTokens":10,"reasoningTokens":5}}}}}}}}}}}}"#
        )
    }

    #[test]
    fn a_turns_usage_is_read_once_and_a_subagents_not_at_all() {
        let dir = testing::dir("grok");
        testing::write(&dir.join("sessions/p/s1/summary.json"), r#"{"info":{"cwd":"/w/p"}}"#);
        testing::write(&dir.join("sessions/p/s1/updates.jsonl"), &format!("{}\n", turn("a")));
        testing::write(&dir.join("sessions/p/s2/summary.json"), r#"{"info":{"cwd":"/w/p"},"session_kind":"subagent"}"#);
        testing::write(&dir.join("sessions/p/s2/updates.jsonl"), &format!("{}\n", turn("child")));
        let mut r = Grok::new(dir.clone());
        let got = r.read(1_798_000_000.0);
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].harness.as_ref(), got[0].model.as_str(), got[0].cwd.as_deref()), ("grok-build", "grok-x", Some(Path::new("/w/p"))));
        assert_eq!(got[0].n, Counts { input: 30, output: 20, cache_read: 60, cache_write: 10 });
        assert!(r.read(1_798_000_000.0).is_empty());
        testing::append(&dir.join("sessions/p/s1/updates.jsonl"), &format!("{}\n", turn("b")));
        assert_eq!(r.read(1_798_000_000.0).len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}

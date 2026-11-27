//! Versioned upload boundary. Validate sealed metadata; never rewrite a hashed event.
use parallax_core::event::{Event, MAX_CHANGES, MAX_PATHS, MAX_PATH_LEN, VERSION};
use parallax_core::privacy::{is_file_id, is_project_id};
use serde_json::Value;

const COMMON: &[&str] = &["v", "ts", "project", "harness", "kind", "prev", "hash"];

fn keys(v: &Value, allowed: &[&str]) -> bool {
    v.as_object().is_some_and(|m| m.keys().all(|k| allowed.contains(&k.as_str())))
}

pub fn validate(v: &Value) -> Result<(), &'static str> {
    let m = v.as_object().ok_or("metadata must be an object")?;
    if v.get("v").and_then(Value::as_u64) != Some(VERSION as u64) {
        return Err("unsupported event version");
    }
    let fields: &[&str] = match v.get("kind").and_then(Value::as_str) {
        Some("start") => &["version", "os"],
        Some("backends") => &["focus", "idle"],
        Some("prompt") => &["words", "pasted", "model", "session", "shape", "version"],
        Some("agent_start") => &["session"],
        Some("reply_done") => &["session", "reply_words", "tools", "files_changed", "model"],
        Some("answered") => &["session", "asked", "why", "shown_words", "answer_words"],
        Some("focus") => &["class"],
        Some("present") => &["input"],
        Some("idle" | "resume") => &[],
        Some("file_save") => &["count", "paths"],
        Some("commit") => &["sha", "files", "added", "removed", "authored", "committed", "via", "changes", "replaces"],
        Some("diff") => &["files", "added", "removed", "changes"],
        Some("agent_edit") => &["session", "path", "added", "removed"],
        Some("agent_commit") => &["session", "sha"],
        Some("heartbeat") => &["at", "editor", "language", "category", "path", "write", "ai_lines", "human_lines"],
        Some("ai_heartbeat") => &["at", "sent", "agent", "path", "language", "write", "ai_lines"],
        Some("wakatime_setup") => &["relay", "cli", "shadow", "ai_sync"],
        Some("project_alias") => &["from"],
        Some("pause") => &["until"],
        _ => return Err("unsupported event kind"),
    };
    if m.keys().any(|k| !COMMON.contains(&k.as_str()) && !fields.contains(&k.as_str())) {
        return Err("unsupported metadata field");
    }
    if serde_json::from_value::<Event>(v.clone()).is_err() {
        return Err("invalid metadata type");
    }
    for field in ["project", "from"] {
        if let Some(value) = v.get(field).filter(|v| !v.is_null()) {
            if !value.as_str().is_some_and(is_project_id) {
                return Err("raw project names are unsupported; upgrade the agent and connect a new device chain");
            }
        }
    }
    for (field, variants) in [
        ("via", &["commit", "amend", "cherry_pick", "revert", "rebase", "arrived", "unknown"][..]),
        ("why", &["question", "plan", "permission", "unknown"][..]),
        ("class", &["agent_terminal", "editor", "testing", "browser_unknown", "other", "terminal", "agent_app", "web_agent", "docs", "unknown"][..]),
    ] {
        if let Some(value) = v.get(field).filter(|v| !v.is_null()) {
            if !value.as_str().is_some_and(|s| variants.contains(&s)) {
                return Err("unsupported metadata value");
            }
        }
    }
    for (k, value) in m {
        if let Some(s) = value.as_str() {
            let max = match k.as_str() {
                "path" => MAX_PATH_LEN,
                "project" | "from" => 200,
                "session" => 256,
                _ => 128,
            };
            if s.len() > max || s.chars().any(char::is_control) {
                return Err("invalid metadata string");
            }
        }
    }
    for k in ["hash", "prev"] {
        if !v.get(k).and_then(Value::as_str).is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())) {
            return Err("invalid chain hash");
        }
    }
    if let Some(input) = v.get("input").filter(|x| !x.is_null()) {
        if !input.as_str().is_some_and(|s| s.len() == 15 && s.bytes().all(|b| b.is_ascii_hexdigit())) {
            return Err("invalid input mask");
        }
    }
    if let Some(s) = v.get("path").and_then(Value::as_str) {
        if !is_file_id(s) {
            return Err("raw paths are unsupported; upgrade the agent and connect a new device chain");
        }
    }
    if let Some(paths) = v.get("paths") {
        let paths = paths.as_array().ok_or("invalid paths")?;
        if paths.len() > MAX_PATHS || paths.iter().any(|p| !p.as_str().is_some_and(is_file_id)) {
            return Err("raw paths are unsupported; upgrade the agent and connect a new device chain");
        }
    }
    if let Some(changes) = v.get("changes") {
        let changes = changes.as_array().ok_or("invalid changes")?;
        if changes.len() > MAX_CHANGES
            || changes.iter().any(|c| !keys(c, &["path", "added", "removed"]) || !c.get("path").and_then(Value::as_str).is_some_and(is_file_id))
        {
            return Err("invalid change metadata");
        }
    }
    if let Some(shape) = v.get("shape").filter(|x| !x.is_null()) {
        if !keys(
            shape,
            &[
                "chars",
                "lines",
                "blank",
                "indented",
                "trailing",
                "markdown",
                "rules",
                "logish",
                "symbols",
                "digits",
                "typographic",
                "pictographs",
                "sentences",
                "capitalized",
                "ended",
                "casual",
                "marked",
            ],
        ) {
            return Err("invalid prompt shape");
        }
        if let Some(marked) = shape.get("marked").filter(|x| !x.is_null()) {
            if !keys(marked, &["pastes", "words"]) {
                return Err("invalid paste metadata");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use parallax_core::event::{Kind, GENESIS};
    use serde_json::json;
    #[test]
    fn schema_accepts_metadata_and_rejects_content_and_absolute_paths() {
        let mut e = Event::new(
            100.0,
            Some(format!("project:v1:{}", "a".repeat(64))),
            Kind::Prompt { words: 4, pasted: false, model: None, session: "session".into(), shape: Some(Default::default()), version: None },
        );
        e.seal(GENESIS);
        let v = serde_json::to_value(e).unwrap();
        assert_eq!(validate(&v), Ok(()));
        let mut named = v.clone();
        named["project"] = json!("private-owner/private-repo");
        assert!(validate(&named).unwrap_err().starts_with("raw project names"));
        for extra in ["prompt", "source", "screenshot", "keystrokes", "window_title"] {
            let mut x = v.clone();
            x[extra] = json!("private content");
            assert_eq!(validate(&x), Err("unsupported metadata field"));
        }
        let mut x = v.clone();
        x["shape"]["text"] = json!("private content");
        assert_eq!(validate(&x), Err("invalid prompt shape"));
        for bad in ["/home/name/project/file.rs", "C:\\Users\\Name\\file.rs", "../private", "https://example.com/private"] {
            assert!(!is_file_id(bad));
        }
        assert!(!is_file_id("src/main.rs"));
        assert!(is_file_id(&format!("file:v1:{}", "a".repeat(64))));
    }
}

//! Versioned upload boundary. Validate sealed metadata; never rewrite a hashed event.
use parallax_core::event::{Event, MAX_CHANGES, MAX_PATHS, MAX_PATH_LEN, VERSION};
use serde_json::Value;

const COMMON: &[&str] = &["v", "ts", "project", "harness", "kind", "prev", "hash"];

fn relative_path(s: &str) -> bool {
    !s.is_empty() && s.len() <= MAX_PATH_LEN && !s.starts_with(['/', '\\'])
        && !s.contains(':') && !s.chars().any(char::is_control)
        && !s.split(['/', '\\']).any(|p| p == "..")
}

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
    for (k, value) in m {
        if let Some(s) = value.as_str() {
            let max = match k.as_str() { "path" => MAX_PATH_LEN, "project" | "from" => 200, "session" => 256, _ => 128 };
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
        if !relative_path(s) { return Err("path must be repository-relative"); }
    }
    if let Some(paths) = v.get("paths") {
        let paths = paths.as_array().ok_or("invalid paths")?;
        if paths.len() > MAX_PATHS || paths.iter().any(|p| !p.as_str().is_some_and(relative_path)) {
            return Err("invalid relative paths");
        }
    }
    if let Some(changes) = v.get("changes") {
        let changes = changes.as_array().ok_or("invalid changes")?;
        if changes.len() > MAX_CHANGES || changes.iter().any(|c| !keys(c, &["path", "added", "removed"]) || !c.get("path").and_then(Value::as_str).is_some_and(relative_path)) {
            return Err("invalid change metadata");
        }
    }
    if let Some(shape) = v.get("shape").filter(|x| !x.is_null()) {
        if !keys(shape, &["chars", "lines", "blank", "indented", "trailing", "markdown", "rules", "logish", "symbols", "digits", "typographic", "pictographs", "sentences", "capitalized", "ended", "casual", "marked"]) {
            return Err("invalid prompt shape");
        }
        if let Some(marked) = shape.get("marked").filter(|x| !x.is_null()) {
            if !keys(marked, &["pastes", "words"]) { return Err("invalid paste metadata"); }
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
        let mut e = Event::new(100.0, Some("owner/repo".into()), Kind::Prompt { words: 4, pasted: false, model: None, session: "session".into(), shape: Some(Default::default()), version: None });
        e.seal(GENESIS);
        let v = serde_json::to_value(e).unwrap();
        assert_eq!(validate(&v), Ok(()));
        for extra in ["prompt", "source", "screenshot", "keystrokes", "window_title"] {
            let mut x = v.clone(); x[extra] = json!("private content");
            assert_eq!(validate(&x), Err("unsupported metadata field"));
        }
        let mut x = v.clone(); x["shape"]["text"] = json!("private content");
        assert_eq!(validate(&x), Err("invalid prompt shape"));
        for bad in ["/home/name/project/file.rs", "C:\\Users\\Name\\file.rs", "../private", "https://example.com/private"] { assert!(!relative_path(bad)); }
        assert!(relative_path("src/main.rs"));
    }
}

//! `parallax note` and `parallax notes`: what you write down stays in notes.jsonl in the data folder, which is never
//! uploaded. The log gets only that a note was written: no text, length or project.

use std::fs::{self, OpenOptions};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use chrono::{Local, TimeZone};
use parallax_core::account::atomic_write_private;
use parallax_core::paths;
use parallax_core::project::project_of;
use serde::{Deserialize, Serialize};
use serde_json::json;

const FILE: &str = "notes.jsonl";
const LOCK: &str = "notes.lock";
const MAX_CHARS: usize = 10_000;
const USAGE: &str = "usage: parallax note \"what you did or plan to do\"\n       parallax notes [delete <number>]";

#[derive(Debug, Serialize, Deserialize)]
struct Note {
    id: u64,
    ts: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    project: Option<String>,
    text: String,
}

/// Reads and rewrites the notes under a lock, so two commands at once lose nothing. Lines this version can't read are
/// kept as they are.
fn change<T>(dir: &Path, edit: impl FnOnce(&mut Vec<String>) -> Result<T>) -> Result<T> {
    paths::ensure_data_dir_at(dir)?;
    let lock = OpenOptions::new().create(true).truncate(false).write(true).open(dir.join(LOCK))?;
    lock.lock()?;
    let file = dir.join(FILE);
    let mut lines: Vec<String> = match fs::read_to_string(&file) {
        Ok(text) => text.lines().map(String::from).collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e).with_context(|| format!("reading {}", file.display())),
    };
    let out = edit(&mut lines)?;
    let body: String = lines.iter().map(|l| format!("{l}\n")).collect();
    atomic_write_private(&file, body.as_bytes()).with_context(|| format!("writing {}", file.display()))?;
    Ok(out)
}

fn read(line: &str) -> Option<Note> {
    serde_json::from_str(line).ok()
}

fn add(dir: &Path, text: &str, project: Option<String>, ts: f64) -> Result<u64> {
    change(dir, |lines| {
        let id = lines.iter().filter_map(|l| read(l)).map(|n| n.id).max().unwrap_or(0) + 1;
        lines.push(serde_json::to_string(&Note { id, ts, project, text: text.to_string() })?);
        Ok(id)
    })
}

fn delete(dir: &Path, id: u64) -> Result<bool> {
    change(dir, |lines| {
        let before = lines.len();
        lines.retain(|l| read(l).is_none_or(|n| n.id != id));
        Ok(lines.len() < before)
    })
}

fn list(dir: &Path) -> Vec<Note> {
    fs::read_to_string(dir.join(FILE)).unwrap_or_default().lines().filter_map(read).collect()
}

fn shown(note: &Note) -> String {
    let when = Local.timestamp_opt(note.ts as i64, 0).earliest().map(|t| t.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default();
    let project = note.project.as_deref().map(|p| format!("  [{p}]")).unwrap_or_default();
    // A note is text someone may have pasted: nothing in it gets to steer the terminal.
    let text: String = note.text.chars().map(|c| if c.is_control() && c != '\n' { ' ' } else { c }).collect();
    format!("#{}  {when}{project}\n    {}", note.id, text.replace('\n', "\n    "))
}

pub fn note(args: &[String]) -> Result<()> {
    let text = args.join(" ");
    let text = text.trim();
    if text.is_empty() || text == "-h" || text == "--help" {
        bail!("{USAGE}");
    }
    if text.chars().count() > MAX_CHARS {
        bail!("a note can be at most {MAX_CHARS} characters");
    }
    let folder = std::env::current_dir()?;
    let project = project_of(&folder).map(|p| p.id);
    let ts = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs_f64();
    let id = add(&paths::data_dir(), text, project, ts)?;
    println!("Noted as #{id}. It stays on this computer.");
    // Only that a note was written, and nothing at all from an excluded folder. A note needs no parallaxd.
    let _ = crate::local_api::evidence(&json!({ "event": "note", "folder": folder }));
    Ok(())
}

pub fn notes(args: &[String]) -> Result<()> {
    let dir = paths::data_dir();
    match args {
        [] => {
            let all = list(&dir);
            if all.is_empty() {
                println!("No notes. Write one with: parallax note \"...\"");
            }
            for note in &all {
                println!("{}", shown(note));
            }
        }
        [word, id] if word == "delete" => {
            let id: u64 = id.trim_start_matches('#').parse().context(USAGE)?;
            if !delete(&dir, id)? {
                bail!("there is no note #{id}");
            }
            println!("Deleted note #{id}.");
        }
        _ => bail!("{USAGE}"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_kept_listed_and_deleted_for_good() {
        let dir = std::env::temp_dir().join(format!("parallax-notes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(add(&dir, "first secret", Some("o/app".into()), 1_700_000_000.0).unwrap(), 1);
        assert_eq!(add(&dir, "second\n\u{1b}[31mred", None, 1_700_000_100.0).unwrap(), 2);
        assert_eq!(list(&dir).len(), 2);
        assert!(!shown(&list(&dir)[1]).contains('\u{1b}'));
        assert!(delete(&dir, 1).unwrap());
        assert!(!delete(&dir, 1).unwrap());
        let left = fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(left.contains("second") && !left.contains("first secret"), "{left}");
        assert!(!fs::read_dir(&dir).unwrap().any(|f| fs::read_to_string(f.unwrap().path()).unwrap_or_default().contains("first secret")));
        let _ = fs::remove_dir_all(dir);
    }
}

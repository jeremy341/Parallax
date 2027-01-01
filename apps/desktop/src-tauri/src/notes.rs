//! The notes written with `parallax note`, read for the day timeline, and added or deleted by running that same
//! command. They stay in the tracker's `notes.jsonl` on this computer. A note counts no time.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::{bridge, repo};

const FILE: &str = "notes.jsonl";
const MOST_CHARS: usize = 2_000;

#[derive(Deserialize)]
struct Line {
    id: u64,
    ts: f64,
    #[serde(default)]
    project: Option<String>,
    text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Note {
    pub id: u64,
    pub at_ms: i64,
    pub project: Option<String>,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct Notes {
    /// Oldest first
    notes: Vec<Note>,
    /// The projects a note can be filed under: those with a known folder.
    projects: Vec<String>,
}

/// Every note that can be read. A line this version cannot read is left to the tracker.
pub(crate) fn read(data_dir: &Path) -> Vec<Note> {
    let text = fs::read_to_string(data_dir.join(FILE)).unwrap_or_default();
    let mut notes: Vec<Note> = text
        .lines()
        .filter_map(|line| serde_json::from_str::<Line>(line).ok())
        .map(|line| Note {
            id: line.id,
            at_ms: (line.ts * 1000.0) as i64,
            project: line.project,
            text: line.text,
        })
        .collect();
    notes.sort_by_key(|note| (note.at_ms, note.id));
    notes
}

fn all(data_dir: &Path) -> Notes {
    let mut projects: Vec<String> = repo::roots(data_dir).into_keys().collect();
    projects.sort();
    Notes {
        notes: read(data_dir),
        projects,
    }
}

/// The command reads the project from the folder it runs in.
fn folder_for(data_dir: &Path, project: Option<&str>) -> Result<PathBuf, String> {
    match project {
        Some(project) => repo::roots(data_dir).remove(project).ok_or_else(|| {
            format!("No folder is known for {project}. Write the note from that folder with parallax note.")
        }),
        // The top of the drive belongs to no project.
        None => Ok(Path::new(&std::env::var_os("SystemDrive").unwrap_or_default())
            .join(std::path::MAIN_SEPARATOR_STR)),
    }
}

/// Runs `parallax` with `args` in `folder`, and says what it said when it fails.
fn run(cli: &Path, folder: &Path, args: &[&str]) -> Result<(), String> {
    let mut command = Command::new(cli);
    command
        .args(args)
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command
        .output()
        .map_err(|_| "The tracker could not be run.".to_string())?;
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    let said: String = said.trim().chars().take(300).collect();
    Err(if said.is_empty() {
        "The tracker could not change the note.".to_string()
    } else {
        said
    })
}

fn cli() -> Result<PathBuf, String> {
    bridge::cli_path()
        .filter(|cli| cli.is_file())
        .ok_or_else(|| "The tracker is not installed.".to_string())
}

#[tauri::command(async)]
pub fn notes_list() -> Notes {
    all(&bridge::data_dir())
}

#[tauri::command(async)]
pub fn note_add(text: String, project: Option<String>) -> Result<Notes, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Write something first.".to_string());
    }
    if text.chars().count() > MOST_CHARS {
        return Err(format!("A note can be at most {MOST_CHARS} characters."));
    }
    // The command takes these two for a call for help.
    if text == "-h" || text == "--help" {
        return Err("Write something first.".to_string());
    }
    let dir = bridge::data_dir();
    let folder = folder_for(&dir, project.as_deref())?;
    run(&cli()?, &folder, &["note", text])?;
    Ok(all(&dir))
}

#[tauri::command(async)]
pub fn note_delete(id: u64) -> Result<Notes, String> {
    let dir = bridge::data_dir();
    run(
        &cli()?,
        &folder_for(&dir, None)?,
        &["notes", "delete", &id.to_string()],
    )?;
    Ok(all(&dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_read_oldest_first_and_odd_lines_are_passed_over() {
        let dir = std::env::temp_dir().join(format!("parallax-app-notes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert!(read(&dir).is_empty());
        fs::write(
            dir.join(FILE),
            "{\"id\":2,\"ts\":200.5,\"text\":\"later\"}\nnot a note\n{\"id\":1,\"ts\":100,\"project\":\"o/app\",\"text\":\"first\"}\n",
        )
        .unwrap();
        let notes = read(&dir);
        assert_eq!(notes.iter().map(|n| n.id).collect::<Vec<_>>(), [1, 2]);
        assert_eq!((notes[0].at_ms, notes[1].at_ms), (100_000, 200_500));
        assert_eq!(notes[0].project.as_deref(), Some("o/app"));
        assert!(folder_for(&dir, Some("o/app")).is_err());
        let _ = fs::remove_dir_all(dir);
    }
}

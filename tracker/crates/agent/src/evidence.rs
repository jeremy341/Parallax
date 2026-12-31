//! What Parallax's own editor plugin and `parallax run` / `parallax note` tell parallaxd, over the signed local API.
//! Paths arrive over loopback to find the project and to honour excluded folders, and nothing else of the request is kept.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use parallax_core::event::{Event, Exit, Kind, Place, TextBlock, Tool, MAX_PATH_LEN, TEXT_BLOCKS_MAX};
use parallax_core::exclude::Exclusions;
use parallax_core::project::{own_folder, project_of, Project};
use serde::Deserialize;

use crate::now;
use crate::screen::{self, Salt};

/// Marks the plugin's heartbeats, so a rule can tell them from a WakaTime plugin's.
pub const SOURCE: &str = "parallax";
/// The plugin says it is there every minute; this long without it and a WakaTime plugin's word counts again.
const HEARD_FOR: Duration = Duration::from_secs(5 * 60);
/// Editor names a WakaTime plugin in the VS Code family sends.
const VS_CODE_FAMILY: [&str; 7] = ["vscode", "vscode-insiders", "vscodium", "codium", "cursor", "windsurf", "hackatime"];

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Editor {
    Vscode,
    Vscodium,
    Cursor,
    Windsurf,
}

impl Editor {
    fn name(self) -> &'static str {
        match self {
            Editor::Vscode => "vscode",
            Editor::Vscodium => "vscodium",
            Editor::Cursor => "cursor",
            Editor::Windsurf => "windsurf",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub enum Report {
    /// Sent every minute and on focus changes. Only a focused window someone is using names a project for the log.
    Focus { editor: Editor, folder: PathBuf, focused: bool, active: bool },
    /// `human_lines` were typed, `ai_lines` are every other line the save changed: agents, formatters, pastes.
    Save { editor: Editor, folder: Option<PathBuf>, file: PathBuf, language: Option<String>, human_lines: u32, ai_lines: u32 },
    /// A diff that was in front and then left. `file` is the changed side, where it is a file of this computer.
    Review { folder: Option<PathBuf>, file: Option<PathBuf>, seconds: u32, lines: u32 },
    /// A test, build or lint run that ended. No editor: `parallax run`, whose folder is where it ran.
    Run { folder: PathBuf, tool: Tool, exit: Exit, seconds: u32, editor: Option<Editor> },
    /// `parallax note` in this folder. The folder is only to honour exclusions; the text never comes here.
    Note { folder: PathBuf },
    /// The parts of a file on screen, when they change. No file or no blocks: nothing readable in front any more.
    Text {
        /// Says who sent it, as the other reports do. The event keeps no editor.
        #[allow(dead_code)]
        editor: Editor,
        folder: Option<PathBuf>,
        file: Option<PathBuf>,
        #[serde(default)]
        blocks: Vec<Block>,
    },
}

/// Block number `at` of a file, with its words.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Block {
    at: u32,
    words: u32,
}

const MAX_REVIEW_SECS: u32 = 24 * 60 * 60;
const MAX_REVIEW_LINES: u32 = 100_000;

/// The projects the plugin was last heard from in.
#[derive(Default)]
pub struct Heard(Mutex<HashMap<String, Instant>>);

impl Heard {
    fn mark(&self, project: &str) {
        if let Ok(mut heard) = self.0.lock() {
            heard.retain(|_, at| at.elapsed() < HEARD_FOR);
            heard.insert(project.to_string(), Instant::now());
        }
    }

    fn recently(&self, project: &str) -> bool {
        self.0.lock().is_ok_and(|h| h.get(project).is_some_and(|at| at.elapsed() < HEARD_FOR))
    }

    /// A WakaTime plugin in the same editor can't tell an agent's save from a typed one. While Parallax's own plugin
    /// reports the project, its heartbeats say where the person is but vouch for no edit. What goes on to Hackatime is
    /// not touched.
    pub fn defer(&self, e: &mut Event) {
        let Some(project) = e.project.as_deref() else { return };
        let Kind::Heartbeat { editor: Some(editor), category, write, human_lines, .. } = &mut e.kind else { return };
        if category.as_deref() != Some(SOURCE) && VS_CODE_FAMILY.contains(&editor.as_str()) && self.recently(project) {
            *write = false;
            *human_lines = None;
        }
    }
}

/// The project a path is in, unless it is excluded or in a hidden folder of the home folder (tools, not your work).
pub fn project_for(path: &Path, ex: &Exclusions) -> Option<Project> {
    if !path.is_absolute() || ex.covers(path) {
        return None;
    }
    let project = project_of(path)?;
    let in_home = dirs::home_dir().is_some_and(|home| project.root.starts_with(home));
    (!in_home || own_folder(&project.root)).then_some(project)
}

fn short_name(text: Option<String>) -> Option<String> {
    text.filter(|t| !t.is_empty() && t.len() <= 40 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"_+#.-".contains(&b)))
}

/// The project and keys of the blocks of a file on screen. None for an excluded or unknown file, or without a salt.
fn file_text(salt: &Salt, folder: Option<&Path>, file: &Path, blocks: &[Block], ex: &Exclusions) -> Option<(String, Vec<TextBlock>)> {
    if folder.is_some_and(|f| ex.covers(f)) {
        return None;
    }
    let project = project_for(file, ex)?;
    let canonical = file.canonicalize().ok()?;
    let keyed: Option<Vec<TextBlock>> =
        blocks.iter().map(|b| Some(TextBlock { key: salt.file_block(&canonical, b.at)?, words: b.words })).collect();
    Some((project.id, screen::bounded(keyed?)))
}

/// The event to record for a report, if any. The recorder writes text on screen only when it changes.
pub fn event(report: Report, heard: &Heard, ex: &Exclusions, salt: &Salt) -> Option<Event> {
    let at = now();
    let heartbeat = |editor: Editor, language, path, write, human_lines, ai_lines| Kind::Heartbeat {
        at,
        editor: Some(editor.name().to_string()),
        language,
        category: Some(SOURCE.to_string()),
        path,
        write,
        human_lines,
        ai_lines,
    };
    match report {
        Report::Focus { editor, folder, focused, active } => {
            let project = project_for(&folder, ex)?;
            heard.mark(&project.id);
            (focused && active).then(|| Event::new(at, Some(project.id), heartbeat(editor, None, None, false, None, None)))
        }
        Report::Save { editor, folder, file, language, human_lines, ai_lines } => {
            if folder.is_some_and(|f| ex.covers(&f)) {
                return None;
            }
            let project = project_for(&file, ex)?;
            heard.mark(&project.id);
            let path = file
                .strip_prefix(&project.root)
                .ok()
                .map(|rel| rel.to_string_lossy().replace('\\', "/"))
                .filter(|rel| !rel.is_empty() && rel.len() <= MAX_PATH_LEN);
            // A save that says nothing about who changed it must not read as a typed one.
            let write = human_lines > 0 || ai_lines > 0;
            let kind = heartbeat(editor, short_name(language), path, write, Some(human_lines.into()), Some(ai_lines.into()));
            Some(Event::new(at, Some(project.id), kind))
        }
        Report::Review { folder, file, seconds, lines } => {
            if [&folder, &file].into_iter().flatten().any(|p| ex.covers(p)) {
                return None;
            }
            let project = file.or(folder).and_then(|p| project_for(&p, ex))?;
            let kind = Kind::DiffReview { seconds: seconds.min(MAX_REVIEW_SECS), lines: lines.min(MAX_REVIEW_LINES) };
            (seconds > 0).then(|| Event::new(at, Some(project.id), kind))
        }
        Report::Text { folder, file, mut blocks, .. } => {
            // No more are hashed than one event can say.
            blocks.retain(|b| b.words > 0);
            blocks.truncate(TEXT_BLOCKS_MAX);
            // A salt that can't be had records no text at all, not even that there is none.
            salt.ready().then_some(())?;
            let shown = file.filter(|_| !blocks.is_empty()).and_then(|file| file_text(salt, folder.as_deref(), &file, &blocks, ex));
            let (project, blocks) = shown.map_or((None, Vec::new()), |(project, blocks)| (Some(project), blocks));
            Some(Event::new(at, project, Kind::ScreenText { place: Place::Editor, blocks }))
        }
        Report::Note { folder } => (!ex.covers(&folder)).then(|| Event::new(at, None, Kind::Note {})),
        Report::Run { folder, tool, exit, seconds, editor } => {
            let project = project_for(&folder, ex)?;
            let editor = editor.map(|e| e.name().to_string());
            Some(Event::new(at, Some(project.id), Kind::ToolRun { tool, exit, seconds: seconds.min(MAX_REVIEW_SECS), editor }))
        }
    }
}

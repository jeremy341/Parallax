//! Token counts another tool's plug-in, or the person's own script, writes as JSON lines (tracker/docs/token-plugins.md).
//! Files are read, never run. Only the fields below are taken from a line; anything else in it is ignored.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;

use super::{keep, unix, Counts, Reader, Use};

/// The folder in the tracker's data directory.
pub const FOLDER: &str = "token-plugins";
const MAX_FILES: usize = 32;
const MAX_FILE: u64 = 16 * 1024 * 1024;
const MAX_LINE: usize = 4096;
const MAX_COUNT: u64 = 1_000_000_000;
const MAX_ID: usize = 128;
const MAX_TOOL: usize = 32;
const MAX_MODEL: usize = 100;
const MAX_PROJECT: usize = 1024;
// What one run of the tracker takes in from the folder. The server's daily upload allowance is shared with real
// activity, so a script that goes wrong must not use it up.
const MAX_REPLIES: usize = 200_000;
const MAX_PAIRS: usize = 64;
const MAX_FOLDERS: usize = 100;
/// A clock a little ahead is fine, a date in the future is not.
const AHEAD: f64 = 3600.0;
/// Names a line can't use: the tools Parallax reads itself, however they are spelled.
const TAKEN: [&str; 8] = ["claude", "claudecode", "codex", "opencode", "antigravity", "grok", "grokbuild", "claudedesktop"];

#[derive(Deserialize)]
struct Line {
    id: String,
    time: String,
    tool: String,
    model: String,
    project: Option<String>,
    #[serde(default)]
    input: u64,
    #[serde(default)]
    output: u64,
    #[serde(default)]
    cache_read: u64,
    #[serde(default)]
    cache_write: u64,
    #[serde(default)]
    reasoning: u64,
}

fn tool_name(s: &str) -> bool {
    let bare: String = s.chars().filter(|c| !matches!(c, '-' | '_')).collect();
    s.len() <= MAX_TOOL
        && s.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
        && !TAKEN.contains(&bare.as_str())
}

fn plain(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control)
}

// Only a folder on this computer: looking at a network share would go out to it.
fn local_folder(s: &str) -> bool {
    let b = s.as_bytes();
    s.len() <= MAX_PROJECT
        && !s.chars().any(char::is_control)
        && if cfg!(windows) {
            b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'/' | b'\\')
        } else {
            s.starts_with('/') && !s.starts_with("//")
        }
}

fn parse(line: &str, now: f64, since: f64) -> Option<Use> {
    // Windows editors and scripts often start a file with a byte order mark.
    let line = line.trim_start_matches('\u{feff}');
    // An array would fill the same fields by position.
    if line.len() > MAX_LINE || !line.trim_start().starts_with('{') {
        return None;
    }
    let l: Line = serde_json::from_str(line).ok()?;
    let counts = [l.input, l.output, l.cache_read, l.cache_write, l.reasoning];
    if !tool_name(&l.tool) || !plain(&l.model, MAX_MODEL) || !plain(&l.id, MAX_ID) || counts.iter().any(|&n| n > MAX_COUNT) {
        return None;
    }
    // A folder that can't be checked against the excluded ones leaves the line out.
    let cwd = match l.project {
        Some(p) if local_folder(&p) => Some(PathBuf::from(p)),
        Some(_) => return None,
        None => None,
    };
    let ts = unix(Some(&l.time)).filter(|ts| *ts <= now + AHEAD)?;
    // Counted as output, as for the tools Parallax reads itself.
    let n = Counts { input: l.input, output: l.output + l.reasoning, cache_read: l.cache_read, cache_write: l.cache_write };
    keep(Use { ts, harness: l.tool.into(), model: l.model, cwd, key: l.id, n }, since)
}

/// The `.jsonl` files directly in the folder, by name. Links are not followed, the folder's own included.
fn files(dir: &Path) -> Vec<(PathBuf, u64)> {
    if !fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
        return Vec::new();
    }
    let mut files: Vec<(PathBuf, u64)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "jsonl"))
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| Some((e.path(), e.metadata().ok()?.len())))
        .filter(|(_, len)| *len <= MAX_FILE)
        .collect();
    files.sort();
    files.truncate(MAX_FILES);
    files
}

/// Whether there is room for this one, which is then taken.
fn room<T: Hash + Eq>(held: &mut HashSet<T>, value: T, max: usize) -> bool {
    held.contains(&value) || (held.len() < max && held.insert(value))
}

#[derive(Default)]
struct Held {
    replies: HashSet<u64>,
    pairs: HashSet<(String, String)>,
    folders: HashSet<PathBuf>,
}

impl Held {
    fn admit(&mut self, u: &Use) -> bool {
        let mut reply = DefaultHasher::new();
        (&u.harness, &u.key).hash(&mut reply);
        room(&mut self.pairs, (u.harness.to_string(), u.model.clone()), MAX_PAIRS)
            && u.cwd.as_ref().is_none_or(|cwd| room(&mut self.folders, cwd.clone(), MAX_FOLDERS))
            && room(&mut self.replies, reply.finish(), MAX_REPLIES)
    }
}

pub struct Plugin {
    dir: PathBuf,
    // How far each file has been read: the end of its last whole line.
    offsets: HashMap<PathBuf, u64>,
    held: Held,
}

impl Plugin {
    pub fn new(dir: PathBuf) -> Plugin {
        Plugin { dir, offsets: HashMap::new(), held: Held::default() }
    }
}

impl Reader for Plugin {
    fn read(&mut self, since: f64) -> Vec<Use> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
        let files = files(&self.dir);
        self.offsets.retain(|p, _| files.iter().any(|(f, _)| f == p));
        let mut out = Vec::new();
        for (path, len) in files {
            let offset = self.offsets.entry(path.clone()).or_default();
            // Shorter than what was read: it was started again.
            if len < *offset {
                *offset = 0;
            }
            if len == *offset {
                continue;
            }
            let Ok(mut file) = fs::File::open(&path) else { continue };
            let mut new = Vec::new();
            if file.seek(SeekFrom::Start(*offset)).is_err() || file.take(len - *offset).read_to_end(&mut new).is_err() {
                continue;
            }
            // A last line with no newline yet is still being written.
            let Some(end) = new.iter().rposition(|&b| b == b'\n') else { continue };
            *offset += end as u64 + 1;
            let held = &mut self.held;
            let uses = new[..end].split(|&b| b == b'\n').filter_map(|l| parse(std::str::from_utf8(l).ok()?, now, since));
            out.extend(uses.filter(|u| held.admit(u)));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing;
    use super::*;

    const DOC: &str = include_str!("../../../../docs/token-plugins.md");
    const T: f64 = 1_798_707_600.0; // 2026-12-31T09:00:00Z

    // The worked example in the docs: the first fenced block marked `jsonl`.
    fn example() -> String {
        DOC.replace("\r\n", "\n").split("```jsonl\n").nth(1).and_then(|s| s.split("```").next()).expect("an example in the docs").to_string()
    }

    fn read(dir: &Path, since: f64) -> Vec<Use> {
        Plugin::new(dir.to_path_buf()).read(since)
    }

    #[test]
    fn the_example_in_the_docs_is_read_as_the_docs_say() {
        let mut text = example();
        // Its folder is written for a Unix computer.
        if cfg!(windows) {
            text = text.replace("/home/sam/", "C:/Users/sam/");
        }
        let got: Vec<Use> = text.lines().map(|l| parse(l, T + 86400.0, 0.0).unwrap_or_else(|| panic!("not read: {l}"))).collect();
        assert_eq!(got.len(), 2);
        assert_eq!((got[0].harness.as_ref(), got[0].model.as_str(), got[0].key.as_str(), got[0].ts), ("my-agent", "example-model-1", "session-42/reply-1", T));
        assert_eq!(got[0].n, Counts { input: 1200, output: 450, cache_read: 8000, cache_write: 300 });
        assert!(got[0].cwd.is_some() && got[1].cwd.is_none());
        assert_eq!(got[1].n, Counts { input: 900, output: 250, cache_read: 0, cache_write: 0 }, "reasoning is added to output");
    }

    fn line(id: &str, more: &str) -> String {
        format!(r#"{{"id":"{id}","time":"2026-12-31T09:00:00Z","tool":"my-agent","model":"m","input":1{more}}}"#)
    }

    fn ids(uses: &[Use]) -> Vec<&str> {
        uses.iter().map(|u| u.key.as_str()).collect()
    }

    #[test]
    fn only_new_whole_lines_are_read_and_a_cut_file_starts_again() {
        let dir = testing::dir("plugin-tail");
        let file = dir.join("a.jsonl");
        testing::write(&file, &format!("{}\n{}", line("1", ""), &line("2", "")[..20]));
        let mut r = Plugin::new(dir.clone());
        assert_eq!(ids(&r.read(0.0)), ["1"]);
        assert!(r.read(0.0).is_empty());
        testing::append(&file, &format!("{}\n", &line("2", "")[20..]));
        assert_eq!(ids(&r.read(0.0)), ["2"]);
        testing::write(&file, &format!("{}\n", line("3", "")));
        assert_eq!(ids(&r.read(0.0)), ["3"]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_line_that_breaks_a_rule_is_skipped_and_the_rest_are_read() {
        let dir = testing::dir("plugin-bad");
        let relative = r#","project":"work/x""#;
        let share = r#","project":"\\\\server\\share\\x""#;
        let long = format!(r#","note":"{}""#, "x".repeat(MAX_LINE));
        let bad = [
            "not json".to_string(),
            "[1,2]".to_string(),
            r#"["x","2026-12-31T09:00:00Z","my-agent","m",null,1,1,1,1,1]"#.to_string(),
            line("", ""),
            line(&"i".repeat(MAX_ID + 1), ""),
            line("neg", r#","output":-1"#),
            line("float", r#","output":1.5"#),
            line("huge", &format!(r#","output":{}"#, MAX_COUNT + 1)),
            line("relative", relative),
            line("share", share),
            line("long", &long),
            line("future", "").replace("2026-12-31", "2999-01-01"),
            line("old", "").replace("2026-12-31", "2001-01-01"),
            line("date", "").replace("2026-12-31T09:00:00Z", "yesterday"),
            line("model", "").replace(r#""model":"m""#, r#""model":"""#),
            line("zero", "").replace(r#""input":1"#, r#""input":0"#),
        ];
        let taken = ["claude-code", "claude_code", "claudecode", "claude", "codex", "open-code", "antigravity", "grok-build", "Cursor", "my agent", "-x", ""];
        let taken = taken.iter().map(|t| line("taken", "").replace("my-agent", t));
        let text: Vec<String> = bad.into_iter().chain(taken).chain([line("good", r#","prompt":"secret words","title":"t""#)]).collect();
        testing::write(&dir.join("a.jsonl"), &(text.join("\n") + "\n"));
        let got = read(&dir, T - 86400.0);
        assert_eq!(ids(&got), ["good"]);
        assert!(!format!("{got:?}").contains("secret"), "nothing else in a line is kept");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_folder_that_goes_wrong_is_capped_and_a_byte_order_mark_is_not() {
        let dir = testing::dir("plugin-caps");
        let models: String = (0..MAX_PAIRS + 5).map(|i| line(&format!("m{i}"), "").replace(r#""model":"m""#, &format!(r#""model":"m{i}""#)) + "\n").collect();
        testing::write(&dir.join("a.jsonl"), &format!("\u{feff}{models}"));
        let mut r = Plugin::new(dir.clone());
        let got = r.read(0.0);
        assert_eq!((got.len(), got[0].key.as_str()), (MAX_PAIRS, "m0"));
        // A pair already in stays readable.
        testing::append(&dir.join("a.jsonl"), &(line("again", "").replace(r#""model":"m""#, r#""model":"m0""#) + "\n"));
        assert_eq!(ids(&r.read(0.0)), ["again"]);
        let folder = |i: usize| if cfg!(windows) { format!("C:/w/{i}") } else { format!("/w/{i}") };
        let folders: String = (0..MAX_FOLDERS + 5).map(|i| line(&format!("p{i}"), &format!(r#","project":"{}""#, folder(i))) + "\n").collect();
        fs::remove_file(dir.join("a.jsonl")).unwrap();
        testing::write(&dir.join("b.jsonl"), &folders);
        assert_eq!(Plugin::new(dir.clone()).read(0.0).iter().filter(|u| u.cwd.is_some()).count(), MAX_FOLDERS);
        let mut held = HashSet::new();
        assert!(room(&mut held, 1, 1) && room(&mut held, 1, 1) && !room(&mut held, 2, 1));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn only_plain_jsonl_files_of_a_sane_size_are_read() {
        let dir = testing::dir("plugin-files");
        testing::write(&dir.join("a.txt"), &format!("{}\n", line("txt", "")));
        testing::write(&dir.join("sub/b.jsonl"), &format!("{}\n", line("nested", "")));
        let big = fs::File::create(dir.join("big.jsonl")).unwrap();
        big.set_len(MAX_FILE + 1).unwrap();
        #[cfg(unix)]
        {
            let elsewhere = dir.join("sub/b.jsonl");
            std::os::unix::fs::symlink(&elsewhere, dir.join("link.jsonl")).unwrap();
            std::os::unix::fs::symlink(dir.join("sub"), dir.join("linked")).unwrap();
            assert!(read(&dir.join("linked"), 0.0).is_empty(), "a linked folder");
        }
        assert!(read(&dir, 0.0).is_empty());
        for i in 0..MAX_FILES + 2 {
            testing::write(&dir.join(format!("f{i:02}.jsonl")), &format!("{}\n", line(&i.to_string(), "")));
        }
        // big.jsonl is left out before the count, so the first files by name are the numbered ones.
        assert_eq!(read(&dir, 0.0).len(), MAX_FILES);
        assert!(read(&dir.join("missing"), 0.0).is_empty());
        let _ = fs::remove_dir_all(dir);
    }
}

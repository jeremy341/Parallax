use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};
use walkdir::WalkDir;

use crate::stat::{self, Stat};

const MAX_READ: u64 = 64 * 1024 * 1024;

// Agent logs pile up: thousands of files, a few of them being written. A poll looks at those few, and at the rest only
// when their listing changes or every so often.

/// A file written this recently is looked at on every poll.
const ACTIVE: Duration = Duration::from_secs(15 * 60);
/// The longest a write can go unseen in a file that was quiet and whose listing hasn't caught up.
const ALL_EVERY: Duration = Duration::from_secs(30);
/// With this many files, listing them and looking at each are spaced out by how long they take, to at most one part
/// in forty and one in a hundred of the time. Fewer are listed on every poll.
const MANY: usize = 1000;
const WALK_SHARE: u32 = 40;
const ALL_SHARE: u32 = 100;
const LONGEST: Duration = Duration::from_secs(120);

/// Windows lists the size a file had when its writer last closed it. Elsewhere the listing is current.
const LISTING_LAGS: bool = cfg!(windows);

#[derive(Default)]
struct Known {
    /// What the last listing said, where listing says anything.
    listed: Option<Stat>,
    /// The size and time of the file when it was last read to its end: while both stay, there is nothing to read.
    /// `None` when it hasn't been, so the next poll tries again.
    read_to: Option<(u64, f64)>,
    active_until: Option<Instant>,
    listing: u64,
}

// Adds the logs under a root, each with its size and time where listing it gives them.
type List = dyn Fn(&Path, &mut Vec<(PathBuf, Option<Stat>)>) + Send;

// Before the first poll (and with no restored state) existing content is skipped, so installing the app never imports old history.
pub struct Tail {
    roots: Vec<PathBuf>,
    list: Box<List>,
    offsets: HashMap<PathBuf, u64>,
    since: Option<f64>,
    files: Vec<(PathBuf, Option<Stat>)>,
    known: HashMap<PathBuf, Known>,
    listing: u64,
    listed_at: Option<(Instant, Duration)>,
    all_at: Option<(Instant, Duration)>,
}

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

// `at` is when it was last done and how long it took.
fn due(at: Option<(Instant, Duration)>, every: Duration, share: u32, files: usize) -> bool {
    at.is_none_or(|(at, took)| {
        let wait = if files < MANY { every } else { every.max((took * share).min(LONGEST)) };
        at.elapsed() >= wait
    })
}

impl Tail {
    pub fn new(roots: Vec<PathBuf>, ext: &'static str, skip: fn(&Path) -> bool) -> Tail {
        Tail::stamped(roots, move |root, files| {
            for entry in WalkDir::new(root).into_iter().filter_map(Result::ok) {
                let p = entry.path();
                if entry.file_type().is_file() && p.extension().and_then(|e| e.to_str()) == Some(ext) && !skip(p) {
                    let listed = entry.metadata().ok().map(|m| stat::of(&m));
                    files.push((p.to_path_buf(), listed));
                }
            }
        })
    }

    // For stores where walking every root each poll would be too slow.
    pub fn with(roots: Vec<PathBuf>, list: impl Fn(&Path, &mut Vec<PathBuf>) + Send + 'static) -> Tail {
        Tail::stamped(roots, move |root, files| {
            let mut paths = Vec::new();
            list(root, &mut paths);
            files.extend(paths.into_iter().map(|p| (p, None)));
        })
    }

    fn stamped(roots: Vec<PathBuf>, list: impl Fn(&Path, &mut Vec<(PathBuf, Option<Stat>)>) + Send + 'static) -> Tail {
        Tail {
            roots,
            list: Box::new(list),
            offsets: HashMap::new(),
            since: None,
            files: Vec::new(),
            known: HashMap::new(),
            listing: 0,
            listed_at: None,
            all_at: None,
        }
    }

    /// Whether the last listing had this file.
    pub(crate) fn lists(&self, path: &Path) -> bool {
        self.known.get(path).is_some_and(|k| k.listing == self.listing)
    }

    pub fn poll(&mut self, mut each: impl FnMut(&Path, &str)) {
        self.poll_lines(|path, line, _| each(path, line));
    }

    /// Also says whether the read began at the file's start: a new file, or one rewritten or put back since the last
    /// poll, which can hold lines already read before the rewrite or under another name.
    pub fn poll_lines(&mut self, mut each: impl FnMut(&Path, &str, bool)) {
        let started = now();
        let walk = due(self.listed_at, Duration::ZERO, WALK_SHARE, self.files.len());
        if walk {
            let at = Instant::now();
            self.files.clear();
            for root in &self.roots {
                (self.list)(root, &mut self.files);
            }
            self.listed_at = Some((at, at.elapsed()));
            self.listing += 1;
        }
        let all = due(self.all_at, ALL_EVERY, ALL_SHARE, self.files.len());
        let looking = Instant::now();
        for i in 0..self.files.len() {
            let (path, listed) = &self.files[i];
            let listed = *listed;
            if !self.known.contains_key(path) {
                self.known.insert(path.clone(), Known::default());
            }
            let Some(known) = self.known.get_mut(path) else { continue };
            known.listing = self.listing;
            let offset = self.offsets.get(path).copied();
            let changed = known.listed.is_some() && listed != known.listed;
            known.listed = listed;
            let current = match listed {
                Some(listed) if walk && !LISTING_LAGS => listed,
                _ => {
                    let active = known.active_until.is_some_and(|until| looking < until);
                    // A listing can't tell about a file it gives no size for.
                    if known.read_to.is_some() && listed.is_some() && !changed && !active && !all {
                        continue;
                    }
                    let Some(current) = stat::stat(path) else { continue };
                    current
                }
            };
            let len = current.len;
            let read = (len, current.mtime);
            if changed || known.read_to.is_some_and(|last| last != read) || started - current.mtime < ACTIVE.as_secs_f64() {
                known.active_until = Some(looking + ACTIVE);
            }
            let off = match (offset, self.since) {
                (Some(o), _) => o,
                (None, None) => {
                    self.offsets.insert(path.clone(), len);
                    known.read_to = Some(read);
                    continue;
                }
                (None, Some(since)) if current.mtime < since - 5.0 => {
                    self.offsets.insert(path.clone(), len);
                    known.read_to = Some(read);
                    continue;
                }
                (None, Some(_)) => 0,
            };
            // Nothing new since it was last read through, a last line with no newline yet included.
            if offset.is_some() && known.read_to == Some(read) {
                continue;
            }
            let off = if len < off { 0 } else { off };
            if len == off {
                self.offsets.insert(path.clone(), off);
                known.read_to = Some(read);
                continue;
            }
            known.read_to = None;
            let Ok(mut f) = File::open(path) else { continue };
            if f.seek(SeekFrom::Start(off)).is_err() {
                continue;
            }
            let mut buf = Vec::new();
            if f.take((len - off).min(MAX_READ)).read_to_end(&mut buf).is_err() {
                continue;
            }
            known.read_to = (buf.len() as u64 == len - off).then_some(read);
            let Some(end) = buf.iter().rposition(|&b| b == b'\n') else {
                self.offsets.insert(path.clone(), off);
                continue;
            };
            for line in String::from_utf8_lossy(&buf[..end]).lines() {
                if !line.trim().is_empty() {
                    each(path, line, off == 0);
                }
            }
            self.offsets.insert(path.clone(), off + end as u64 + 1);
        }
        if all {
            self.all_at = Some((looking, looking.elapsed()));
        }
        if walk {
            let listing = self.listing;
            self.known.retain(|_, k| k.listing == listing);
            let known = &self.known;
            self.offsets.retain(|p, _| known.contains_key(p) || stat::exists(p));
            self.since = Some(started);
        }
    }

    pub fn state(&self) -> Value {
        let files: Map<String, Value> =
            self.offsets.iter().map(|(p, o)| (p.to_string_lossy().into_owned(), json!(o))).collect();
        json!({ "since": self.since, "files": files })
    }

    pub fn restore(&mut self, state: &Value) {
        if let Some(files) = state.get("files").and_then(Value::as_object) {
            for (p, o) in files {
                if let Some(o) = o.as_u64() {
                    self.offsets.insert(PathBuf::from(p), o);
                }
            }
        }
        if let Some(s) = state.get("since").and_then(Value::as_f64) {
            self.since = Some(s);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Write;

    use super::*;

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("parallax-tail-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn lines(tail: &mut Tail) -> Vec<String> {
        let mut out = Vec::new();
        tail.poll(|_, line| out.push(line.to_string()));
        out.sort();
        out
    }

    fn append(path: &Path, text: &str) {
        fs::OpenOptions::new().create(true).append(true).open(path).unwrap().write_all(text.as_bytes()).unwrap();
    }

    fn age(path: &Path, secs: u64) {
        let then = SystemTime::now() - Duration::from_secs(secs);
        fs::File::options().write(true).open(path).unwrap().set_modified(then).unwrap();
    }

    #[test]
    fn a_writer_that_keeps_its_log_open_is_read_line_by_line() {
        let root = dir("open");
        let log = root.join("a.jsonl");
        append(&log, "old\n");
        age(&log, 3600);
        let mut tail = Tail::new(vec![root.clone()], "jsonl", |_| false);
        assert!(lines(&mut tail).is_empty(), "history is skipped");
        let mut f = fs::OpenOptions::new().append(true).open(&log).unwrap();
        // The first write after a quiet spell shows at the next look at every file.
        f.write_all(b"one\n").unwrap();
        tail.all_at = None;
        assert_eq!(lines(&mut tail), ["one"]);
        for text in ["two", "three"] {
            writeln!(f, "{text}").unwrap();
            assert_eq!(lines(&mut tail), [text], "then on every poll");
        }
        f.write_all(b"half").unwrap();
        assert!(lines(&mut tail).is_empty());
        assert!(lines(&mut tail).is_empty());
        f.write_all(b" done\n").unwrap();
        assert_eq!(lines(&mut tail), ["half done"]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn quiet_files_are_read_again_once_something_changes_them() {
        let root = dir("quiet");
        let (old, other) = (root.join("old.jsonl"), root.join("other.jsonl"));
        for path in [&old, &other] {
            append(path, "history\n");
            age(path, 86400);
        }
        let mut tail = Tail::new(vec![root.clone()], "jsonl", |_| false);
        assert!(lines(&mut tail).is_empty());
        assert!(lines(&mut tail).is_empty());
        // Closed after writing, so the listing shows it at once.
        append(&old, "resumed\n");
        assert_eq!(lines(&mut tail), ["resumed"]);
        fs::write(&old, "new\n").unwrap();
        assert_eq!(lines(&mut tail), ["new"], "a rewritten file is read from its start");
        let added = root.join("sub").join("b.jsonl");
        fs::create_dir_all(added.parent().unwrap()).unwrap();
        append(&added, "first\n");
        assert_eq!(lines(&mut tail), ["first"], "a new file is found at once");
        assert!(tail.lists(&added) && tail.lists(&other));
        fs::remove_file(&added).unwrap();
        assert!(lines(&mut tail).is_empty());
        assert!(!tail.lists(&added));
        assert!(!tail.state()["files"].as_object().unwrap().keys().any(|k| k.ends_with("b.jsonl")), "forgotten once gone");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn restored_offsets_carry_on_where_they_were() {
        let root = dir("restore");
        let log = root.join("a.jsonl");
        append(&log, "one\n");
        let mut tail = Tail::new(vec![root.clone()], "jsonl", |_| false);
        assert!(lines(&mut tail).is_empty());
        let state = tail.state();
        append(&log, "two\n");
        age(&log, 86400);
        let mut again = Tail::new(vec![root.clone()], "jsonl", |_| false);
        again.restore(&state);
        assert_eq!(lines(&mut again), ["two"]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn truncation_and_same_size_rewrites() {
        let root = dir("rewrite");
        let log = root.join("a.jsonl");
        append(&log, "old\n");
        let mut tail = Tail::new(vec![root.clone()], "jsonl", |_| false);
        assert!(lines(&mut tail).is_empty());
        fs::write(&log, "").unwrap();
        assert!(lines(&mut tail).is_empty());
        append(&log, "a\n");
        assert_eq!(lines(&mut tail), ["a"], "read from its start after being emptied");

        append(&log, "half");
        assert!(lines(&mut tail).is_empty());
        // As long as before, with the unfinished line replaced by a whole one.
        fs::write(&log, "a\nxy\nz").unwrap();
        age(&log, 60);
        assert_eq!(lines(&mut tail), ["xy"]);

        // Neither size nor time moved: taken as unwritten, as a size that stayed always was.
        let time = fs::metadata(&log).unwrap().modified().unwrap();
        fs::write(&log, "a\nxy\nq").unwrap();
        fs::File::options().write(true).open(&log).unwrap().set_modified(time).unwrap();
        tail.all_at = None;
        assert!(lines(&mut tail).is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[test]
    fn a_file_that_cannot_be_opened_is_tried_again_on_the_next_poll() {
        use std::os::windows::fs::OpenOptionsExt;

        let root = dir("locked");
        let log = root.join("a.jsonl");
        append(&log, "old\n");
        age(&log, 3600);
        let mut tail = Tail::new(vec![root.clone()], "jsonl", |_| false);
        assert!(lines(&mut tail).is_empty());
        append(&log, "new\n");
        age(&log, 3600);
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(&log).unwrap();
        assert!(lines(&mut tail).is_empty());
        drop(lock);
        assert_eq!(lines(&mut tail), ["new"]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn between_listings_of_many_files_writes_are_read_and_new_files_wait() {
        let root = dir("many");
        for i in 0..MANY {
            append(&root.join(format!("{i}.jsonl")), "history\n");
        }
        let mut tail = Tail::new(vec![root.clone()], "jsonl", |_| false);
        assert!(lines(&mut tail).is_empty());
        let slow = |tail: &mut Tail| tail.listed_at = Some((Instant::now(), Duration::from_secs(1)));
        slow(&mut tail);
        append(&root.join("0.jsonl"), "more\n");
        append(&root.join("late.jsonl"), "first\n");
        fs::remove_file(root.join("1.jsonl")).unwrap();
        assert_eq!(lines(&mut tail), ["more"]);
        slow(&mut tail);
        assert!(lines(&mut tail).is_empty());
        tail.listed_at = None;
        assert_eq!(lines(&mut tail), ["first"], "found by the next listing, and read from its start");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn slow_work_over_many_files_is_spaced_out() {
        let ago = |ms| Instant::now() - Duration::from_millis(ms);
        let (quick, slow) = (Duration::from_millis(10), Duration::from_millis(100));
        assert!(due(None, ALL_EVERY, ALL_SHARE, MANY));
        assert!(due(Some((ago(0), slow)), Duration::ZERO, WALK_SHARE, MANY - 1), "few files are listed every poll");
        assert!(!due(Some((ago(1000), slow)), Duration::ZERO, WALK_SHARE, MANY));
        assert!(due(Some((ago(4100), slow)), Duration::ZERO, WALK_SHARE, MANY));
        assert!(!due(Some((ago(29_000), quick)), ALL_EVERY, ALL_SHARE, MANY));
        assert!(due(Some((ago(30_000), quick)), ALL_EVERY, ALL_SHARE, MANY));
        assert!(due(Some((ago(121_000), Duration::from_secs(9))), ALL_EVERY, ALL_SHARE, MANY), "never longer than two minutes");
    }
}

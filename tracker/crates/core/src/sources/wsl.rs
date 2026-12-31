//! Agents run inside WSL keep their logs in the distribution's home folders, which Windows reads over
//! `\\wsl.localhost\<distro>\`. Touching such a path starts a stopped distribution, so only the reading thread here does
//! it, and only for distributions `wsl.exe` lists as running. Everything else asks `known_project` and compares paths as
//! written. Not tried against a running distribution: in particular whether reading keeps an idle one awake is unmeasured.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, sync_channel, Receiver, SyncSender};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Map, Value};

use super::{Found, Source};
use crate::event::Kind;
use crate::project::{project_of, Project};

/// Longer than the time an idle distribution takes to stop, so reading one that stopped just after being listed does
/// not start it over and over.
const EVERY: Duration = Duration::from_secs(15);
const MAX_KNOWN: usize = 1024;

static KNOWN: Mutex<Vec<Project>> = Mutex::new(Vec::new());

fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_string()
}

/// Whether the path is inside a WSL distribution.
pub fn is_wsl_path(path: &Path) -> bool {
    let s = slashed(path).to_ascii_lowercase();
    let s = s.strip_prefix("//?/unc/").or_else(|| s.strip_prefix("//")).unwrap_or_default();
    s.starts_with("wsl.localhost/") || s.starts_with("wsl$/")
}

/// The project of a folder inside a distribution, as the reading thread found it. Never touches the folder.
pub fn known_project(path: &Path) -> Option<Project> {
    let path = slashed(path);
    let known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    known
        .iter()
        .filter(|p| path.strip_prefix(&slashed(&p.root)).is_some_and(|rest| rest.is_empty() || rest.starts_with('/')))
        .max_by_key(|p| slashed(&p.root).len())
        .cloned()
}

fn remember(project: Project) {
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    known.retain(|p| p.root != project.root);
    if known.len() >= MAX_KNOWN {
        known.remove(0);
    }
    known.push(project);
}

/// The Windows path of a Linux one: `/mnt/c/x` is `C:\x`, anything else is under the distribution's own share.
pub fn windows_path(share: &Path, linux: &str) -> Option<PathBuf> {
    let parts: Vec<&str> = linux.strip_prefix('/')?.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    let (mut out, parts) = match parts.as_slice() {
        ["mnt", drive, rest @ ..] if drive.len() == 1 && drive.bytes().all(|b| b.is_ascii_alphabetic()) => {
            (PathBuf::from(format!("{}:\\", drive.to_ascii_uppercase())), rest)
        }
        all => (share.to_path_buf(), all),
    };
    for part in parts {
        // A backslash is part of a Linux name and a separator here.
        if *part == ".." || part.contains(['\\', ':']) {
            return None;
        }
        out.push(part);
    }
    Some(out)
}

/// A folder's project inside a distribution. A home folder is never one: its name is the user's.
fn project_in(share: &Path, dir: &Path) -> Option<Project> {
    let project = project_of(dir)?;
    let inside: Vec<_> = project.root.strip_prefix(share).ok()?.components().collect();
    let home = inside.first().is_some_and(|c| c.as_os_str() == "home");
    (inside.len() >= if home { 3 } else { 2 }).then_some(project)
}

/// Names from `wsl.exe -l --running -q`, which writes UTF-16 unless `WSL_UTF8` is set.
pub fn distro_names(out: &[u8]) -> Vec<String> {
    let text = if out.contains(&0) || out.starts_with(&[0xff, 0xfe]) {
        String::from_utf16_lossy(&out.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())
    } else {
        String::from_utf8_lossy(out).into_owned()
    };
    text.lines()
        .map(|l| l.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}' || c == '\0'))
        // Docker's own distributions hold no one's work.
        .filter(|n| !n.is_empty() && !n.starts_with("docker-desktop") && !n.contains(['\\', '/', ':']) && *n != "." && *n != "..")
        .map(str::to_string)
        .collect()
}

#[cfg(windows)]
fn registered() -> bool {
    use windows_sys::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ};

    let path: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Lxss\0".encode_utf16().collect();
    let mut key: HKEY = std::ptr::null_mut();
    // SAFETY: the path ends in a zero and `key` is valid for a write.
    let found = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_READ, &mut key) } == 0;
    if found {
        // SAFETY: just opened.
        unsafe { RegCloseKey(key) };
    }
    found
}

/// The running distributions. None without WSL, when `wsl.exe` fails, or when it takes over five seconds.
#[cfg(windows)]
fn running() -> Vec<String> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    if !registered() {
        return Vec::new();
    }
    let system = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32").join("wsl.exe"));
    let Some(Ok(mut child)) = system.map(|exe| {
        Command::new(exe)
            .args(["--list", "--running", "--quiet"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
    }) else {
        return Vec::new();
    };
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(None) if started.elapsed() < Duration::from_secs(5) => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Vec::new();
            }
        }
    }
    let mut out = Vec::new();
    if let Some(pipe) = child.stdout.take() {
        let _ = pipe.take(64 * 1024).read_to_end(&mut out);
    }
    distro_names(&out)
}

#[derive(Clone, Copy)]
struct Kinds {
    /// The log folder under a home folder.
    folder: [&'static str; 2],
    reader: fn(Vec<PathBuf>) -> Box<dyn Source>,
}

/// What one reading found, with the cursors that go with it.
struct Batch {
    found: Vec<Found>,
    folders: Vec<PathBuf>,
    state: Value,
}

/// The readers of every distribution seen, on the reading thread.
struct Distros {
    kinds: Kinds,
    list: fn() -> Vec<String>,
    share: fn(&str) -> PathBuf,
    readers: HashMap<String, Box<dyn Source>>,
    /// Cursors by distribution, kept while one is stopped.
    saved: Map<String, Value>,
}

impl Distros {
    fn read(&mut self) -> Batch {
        let (mut found, mut folders) = (Vec::new(), BTreeSet::new());
        for distro in (self.list)() {
            let share = (self.share)(&distro);
            if !self.readers.contains_key(&distro) {
                let Ok(homes) = std::fs::read_dir(share.join("home")) else { continue };
                let [agent, logs] = self.kinds.folder;
                let roots = homes.flatten().map(|h| h.path()).chain([share.join("root")]).map(|h| h.join(agent).join(logs)).collect();
                let mut reader = (self.kinds.reader)(roots);
                if let Some(state) = self.saved.get(&distro) {
                    reader.restore(state);
                }
                self.readers.insert(distro.clone(), reader);
            }
            let Some(reader) = self.readers.get_mut(&distro) else { continue };
            let windows = |p: &Path| windows_path(&share, &slashed(p));
            let note = |dir: &Path| {
                if is_wsl_path(dir) || dir.starts_with(&share) {
                    if let Some(p) = project_in(&share, dir) {
                        remember(p);
                    }
                }
            };
            for mut f in reader.poll() {
                f.cwd = f.cwd.as_deref().and_then(windows);
                if let Some(cwd) = &f.cwd {
                    note(cwd);
                }
                if let Kind::AgentEdit { path, .. } = &mut f.kind {
                    if path.starts_with('/') {
                        let Some(mapped) = windows_path(&share, path) else { continue };
                        *path = mapped.to_string_lossy().into_owned();
                    }
                    let file = f.cwd.as_deref().map_or_else(|| PathBuf::from(&*path), |c| c.join(&*path));
                    if let Some(dir) = file.parent() {
                        note(dir);
                    }
                }
                found.push(f);
            }
            for dir in reader.folders().iter().filter_map(|d| windows(d)) {
                note(&dir);
                folders.insert(dir);
            }
            self.saved.insert(distro, reader.state());
        }
        found.sort_by(|a, b| a.ts.total_cmp(&b.ts));
        Batch { found, folders: folders.into_iter().collect(), state: Value::Object(self.saved.clone()) }
    }
}

/// One agent's logs in every running distribution. `poll` only collects what the reading thread has finished, so a
/// share that hangs holds up nothing else.
pub struct Wsl {
    name: &'static str,
    harness: &'static str,
    idle: Option<Distros>,
    worker: Option<(SyncSender<()>, Receiver<Batch>)>,
    state: Value,
    folders: Vec<PathBuf>,
}

impl Wsl {
    fn new(name: &'static str, harness: &'static str, kinds: Kinds, list: fn() -> Vec<String>, share: fn(&str) -> PathBuf) -> Wsl {
        let idle = Distros { kinds, list, share, readers: HashMap::new(), saved: Map::new() };
        Wsl { name, harness, idle: Some(idle), worker: None, state: Value::Object(Map::new()), folders: Vec::new() }
    }
}

/// Claude Code and Codex, the two readers of plain line files. The database readers are left out: SQLite over the share
/// is not safe.
#[cfg(windows)]
pub fn sources() -> Vec<Box<dyn Source>> {
    let share = |distro: &str| PathBuf::from(format!(r"\\wsl.localhost\{distro}"));
    let claude = Kinds { folder: [".claude", "projects"], reader: |r| Box::new(super::claude::Claude::new(r)) };
    let codex = Kinds { folder: [".codex", "sessions"], reader: |r| Box::new(super::codex::Codex::new(r)) };
    vec![
        Box::new(Wsl::new("claude_code_wsl", "claude-code", claude, running, share)),
        Box::new(Wsl::new("codex_wsl", "codex", codex, running, share)),
    ]
}

impl Source for Wsl {
    fn name(&self) -> &'static str {
        self.name
    }

    fn harness(&self) -> &'static str {
        self.harness
    }

    fn poll(&mut self) -> Vec<Found> {
        if let Some(mut distros) = self.idle.take() {
            let (ask, asked) = sync_channel::<()>(1);
            let (done, batches) = channel();
            std::thread::spawn(move || {
                let mut last: Option<Instant> = None;
                while asked.recv().is_ok() {
                    if last.is_some_and(|at| at.elapsed() < EVERY) {
                        continue;
                    }
                    last = Some(Instant::now());
                    if done.send(distros.read()).is_err() {
                        return;
                    }
                }
            });
            self.worker = Some((ask, batches));
        }
        let mut out = Vec::new();
        if let Some((ask, batches)) = &self.worker {
            for batch in batches.try_iter() {
                out.extend(batch.found);
                self.folders.extend(batch.folders);
                self.state = batch.state;
            }
            // Full while a reading is still under way.
            let _ = ask.try_send(());
        }
        out
    }

    fn folders(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.folders)
    }

    fn state(&self) -> Value {
        self.state.clone()
    }

    fn restore(&mut self, state: &Value) {
        if let (Some(distros), Some(saved)) = (&mut self.idle, state.as_object()) {
            distros.saved = saved.clone();
            self.state = state.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Write;

    use super::*;

    // Only asks Windows for the list, which starts nothing.
    #[cfg(windows)]
    #[test]
    #[ignore = "reads this computer's WSL"]
    fn lists_this_computers_running_distributions() {
        println!("registered: {}, running: {:?}", registered(), running());
    }

    #[test]
    fn linux_paths_become_windows_paths() {
        let share = Path::new(r"\\wsl.localhost\Ubuntu");
        let to = |p: &str| windows_path(share, p).map(|p| slashed(&p));
        assert_eq!(to("/home/a/proj").as_deref(), Some("//wsl.localhost/Ubuntu/home/a/proj"));
        assert_eq!(to("/mnt/c/Users/a/proj").as_deref(), Some("C:/Users/a/proj"));
        assert_eq!(to("/mnt/c").as_deref(), Some("C:"));
        assert_eq!(to("/mnt/data/x").as_deref(), Some("//wsl.localhost/Ubuntu/mnt/data/x"), "not a drive");
        for bad in ["relative", "/home/a/../b", "/home/a/b\\c", "/home/a/c:d"] {
            assert_eq!(to(bad), None, "{bad}");
        }
        assert!(is_wsl_path(share) || is_wsl_path(&share.join("home")));
        assert!(is_wsl_path(Path::new(r"\\wsl$\Ubuntu\home")) && is_wsl_path(Path::new(r"\\?\UNC\wsl.localhost\Ubuntu\home")));
        assert!(!is_wsl_path(Path::new(r"C:\Users\a")) && !is_wsl_path(Path::new(r"\\server\share\x")));
    }

    #[test]
    fn distributions_are_read_from_utf16_and_dockers_are_left_out() {
        let utf16 = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        assert_eq!(distro_names(&utf16("Ubuntu\r\ndocker-desktop\r\ndocker-desktop-data\r\nDebian\r\n")), ["Ubuntu", "Debian"]);
        assert_eq!(distro_names(b"Ubuntu-24.04\n"), ["Ubuntu-24.04"]);
        assert!(distro_names(&utf16("\u{feff}")).is_empty());
        assert!(distro_names(b"..\n").is_empty());
    }

    #[test]
    fn a_home_folder_is_never_a_project() {
        let share = std::env::temp_dir().join(format!("parallax-wsl-home-{}", std::process::id()));
        for repo in ["home/ada", "home/ada/game", "root", "srv/site"] {
            fs::create_dir_all(share.join(repo).join(".git")).unwrap();
        }
        assert_eq!(project_in(&share, &share.join("home/ada")), None);
        assert_eq!(project_in(&share, &share.join("root")), None);
        assert_eq!(project_in(&share, &share.join("home/ada/game")).map(|p| p.id).as_deref(), Some("game"));
        assert_eq!(project_in(&share, &share.join("srv/site")).map(|p| p.id).as_deref(), Some("site"));
        let _ = fs::remove_dir_all(&share);
    }

    static LISTED: Mutex<Vec<String>> = Mutex::new(Vec::new());

    fn base() -> PathBuf {
        std::env::temp_dir().join(format!("parallax-wsl-read-{}", std::process::id()))
    }

    fn codex() -> Kinds {
        Kinds { folder: [".codex", "sessions"], reader: |r| Box::new(crate::sources::codex::Codex::new(r)) }
    }

    #[test]
    fn a_running_distribution_is_read_and_a_stopped_one_is_left_alone() {
        let share = base().join("Ubuntu");
        let _ = fs::remove_dir_all(base());
        let sessions = share.join("home/ada/.codex/sessions");
        let repo = share.join("home/ada/game");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(repo.join(".git")).unwrap();
        let log = sessions.join("rollout-2026-12-31T10-00-00-0199c0de-0000-7000-8000-000000000001.jsonl");
        let append = |text: &str| fs::OpenOptions::new().create(true).append(true).open(&log).unwrap().write_all(text.as_bytes()).unwrap();
        append("");

        let list = || LISTED.lock().unwrap().clone();
        let mut distros = Distros { kinds: codex(), list, share: |d| base().join(d), readers: HashMap::new(), saved: Map::new() };
        LISTED.lock().unwrap().push("Ubuntu".into());
        assert!(distros.read().found.is_empty(), "what was already there is history");

        append(concat!(
            r#"{"timestamp":"2026-12-31T10:00:01Z","type":"session_meta","payload":{"id":"0199c0de-0000-7000-8000-000000000001","cwd":"/home/ada/game","originator":"codex_cli_rs","cli_version":"0.50.0"}}"#,
            "\n",
            r#"{"timestamp":"2026-12-31T10:00:02Z","type":"event_msg","payload":{"type":"user_message","message":"please fix the parser"}}"#,
            "\n",
        ));
        LISTED.lock().unwrap().clear();
        let stopped = distros.read();
        assert!(stopped.found.is_empty(), "not listed, not read");
        assert!(stopped.state.get("Ubuntu").is_some(), "its cursors are kept");

        LISTED.lock().unwrap().push("Ubuntu".into());
        let batch = distros.read();
        let prompt = batch.found.iter().find(|f| matches!(f.kind, Kind::Prompt { .. })).expect("the prompt");
        assert_eq!(prompt.cwd.as_deref().map(slashed), Some(slashed(&repo)));
        assert_eq!(known_project(&repo.join("src")).map(|p| p.id).as_deref(), Some("game"));
        assert_eq!(known_project(&share.join("home/ada/gamely")), None);
        let _ = fs::remove_dir_all(base());
    }

    #[test]
    fn a_listing_that_hangs_holds_up_nothing() {
        let hang = || {
            std::thread::sleep(Duration::from_secs(3600));
            Vec::new()
        };
        let mut source = Wsl::new("codex_wsl", "codex", codex(), hang, |d| base().join(d));
        let saved = serde_json::json!({ "Ubuntu": { "since": 1.0 } });
        source.restore(&saved);
        let started = Instant::now();
        for _ in 0..3 {
            assert!(source.poll().is_empty());
        }
        assert!(started.elapsed() < Duration::from_secs(1));
        assert_eq!(source.state(), saved, "cursors are not lost before anything is read");
    }
}

//! The reading thread. See the parent module.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, sync_channel, Receiver, SyncSender};
use std::time::{Duration, Instant};

use serde_json::{Map, Value};

use super::{is_wsl_path, slashed, windows_path, KNOWN};
use crate::event::Kind;
use crate::project::{project_of, Project};
use crate::sources::{Found, Source};

const EVERY: Duration = Duration::from_secs(15);
const MAX_KNOWN: usize = 1024;

fn remember(project: Project) {
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    known.retain(|p| p.root != project.root);
    if known.len() >= MAX_KNOWN {
        known.remove(0);
    }
    known.push(project);
}

/// Whether a `wsl.exe` with this command line is a session in `distro`. One that names none is in the default.
pub(super) fn uses(args: &[String], distro: &str, default: Option<&str>) -> bool {
    if args.is_empty() {
        return false;
    }
    let mut rest = args.iter().skip(1).map(String::as_str);
    let mut named = None;
    while let Some(arg) = rest.next() {
        match arg {
            "-d" | "--distribution" => named = rest.next(),
            "-u" | "--user" | "--cd" | "--shell-type" => {
                rest.next();
            }
            "~" => {}
            // What follows is the command run inside.
            "--" | "-e" | "--exec" => break,
            // Managing WSL opens nothing, and a distribution given by id is not known by name.
            "-l" | "--list" | "-t" | "--terminate" | "-s" | "--set-default" | "--shutdown" | "--status" | "--version"
            | "--update" | "--help" | "--install" | "--export" | "--import" | "--unregister" | "--set-version"
            | "--set-default-version" | "--mount" | "--unmount" | "--manage" | "--distribution-id" => return false,
            a if a.starts_with('-') => {}
            _ => break,
        }
    }
    named.or(default).is_some_and(|n| n.eq_ignore_ascii_case(distro))
}

#[cfg(windows)]
static CLIENTS: std::sync::OnceLock<fn() -> Vec<Vec<String>>> = std::sync::OnceLock::new();

/// Gives the command lines of the running `wsl.exe` processes. Until it is given, nothing is read.
#[cfg(windows)]
pub fn set_clients(list: fn() -> Vec<Vec<String>>) {
    let _ = CLIENTS.set(list);
}

#[cfg(windows)]
fn default_distro() -> Option<String> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};

    let value = |key: &str, name: &str| {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let mut out = [0u16; 256];
        let mut bytes = std::mem::size_of_val(&out) as u32;
        // SAFETY: both names end in a zero, and `bytes` is the size of `out`.
        let status = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), out.as_mut_ptr().cast(), &mut bytes)
        };
        (status == 0).then(|| String::from_utf16_lossy(&out[..(bytes as usize / 2).saturating_sub(1)]))
    };
    let lxss = r"Software\Microsoft\Windows\CurrentVersion\Lxss";
    let id = value(lxss, "DefaultDistribution")?;
    value(&format!(r"{lxss}\{id}"), "DistributionName")
}

/// The running distributions a `wsl.exe` is using.
#[cfg(windows)]
fn in_use() -> Vec<String> {
    let clients = CLIENTS.get().map(|list| list()).unwrap_or_default();
    if clients.is_empty() {
        return Vec::new();
    }
    let default = default_distro();
    running().into_iter().filter(|d| clients.iter().any(|a| uses(a, d, default.as_deref()))).collect()
}

/// A folder's project inside a distribution. A home folder is never one: its name is the user's.
pub(super) fn project_in(share: &Path, dir: &Path) -> Option<Project> {
    let project = project_of(dir)?;
    let inside: Vec<_> = project.root.strip_prefix(share).ok()?.components().collect();
    let home = inside.first().is_some_and(|c| c.as_os_str() == "home");
    (inside.len() >= if home { 3 } else { 2 }).then_some(project)
}

/// Names from `wsl.exe -l --running -q`, which writes UTF-16 unless `WSL_UTF8` is set.
pub(super) fn distro_names(out: &[u8]) -> Vec<String> {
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
pub(super) fn registered() -> bool {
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
pub(super) fn running() -> Vec<String> {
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
pub(super) struct Kinds {
    /// The log folder under a home folder.
    pub(super) folder: [&'static str; 2],
    pub(super) reader: fn(Vec<PathBuf>) -> Box<dyn Source>,
}

/// What one reading found, with the cursors that go with it.
pub(super) struct Batch {
    pub(super) found: Vec<Found>,
    folders: Vec<PathBuf>,
    pub(super) state: Value,
}

/// The readers of every distribution seen, on the reading thread.
pub(super) struct Distros {
    pub(super) kinds: Kinds,
    pub(super) list: fn() -> Vec<String>,
    pub(super) share: fn(&str) -> PathBuf,
    pub(super) readers: HashMap<String, Box<dyn Source>>,
    /// Cursors by distribution, kept while one is stopped.
    pub(super) saved: Map<String, Value>,
}

impl Distros {
    pub(super) fn read(&mut self) -> Batch {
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
    pub(super) fn new(name: &'static str, harness: &'static str, kinds: Kinds, list: fn() -> Vec<String>, share: fn(&str) -> PathBuf) -> Wsl {
        let idle = Distros { kinds, list, share, readers: HashMap::new(), saved: Map::new() };
        Wsl { name, harness, idle: Some(idle), worker: None, state: Value::Object(Map::new()), folders: Vec::new() }
    }
}

/// Claude Code and Codex, the two readers of plain line files. The database readers are left out: SQLite over the share
/// is not safe.
#[cfg(windows)]
pub fn sources() -> Vec<Box<dyn Source>> {
    let share = |distro: &str| PathBuf::from(format!(r"\\wsl.localhost\{distro}"));
    let claude = Kinds { folder: [".claude", "projects"], reader: |r| Box::new(crate::sources::claude::Claude::new(r)) };
    let codex = Kinds { folder: [".codex", "sessions"], reader: |r| Box::new(crate::sources::codex::Codex::new(r)) };
    vec![
        Box::new(Wsl::new("claude_code_wsl", "claude-code", claude, in_use, share)),
        Box::new(Wsl::new("codex_wsl", "codex", codex, in_use, share)),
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

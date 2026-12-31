//! Agents run inside WSL keep their logs in the distribution's home folders, which Windows reads over
//! `\\wsl.localhost\<distro>\`. Touching such a path starts a stopped distribution, so only the reading thread here does
//! it, and only for a distribution `wsl.exe` lists as running and a `wsl.exe` on Windows is using: parallaxd must not be
//! what keeps one awake. Work an agent does with no such window open is read when one is open again. Everything else asks
//! `known_project` and compares paths as written. Not tried against a running distribution: whether reading resets its
//! idle timer is unmeasured, and a distribution opened only through its own launcher (`ubuntu.exe`) is not read.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::project::Project;

#[cfg(any(windows, test))]
mod reading;
#[cfg(windows)]
pub use reading::{set_clients, sources};

pub(super) static KNOWN: Mutex<Vec<Project>> = Mutex::new(Vec::new());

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

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Write;

    use super::reading::{distro_names, project_in, uses, Distros, Kinds, Wsl};
    #[cfg(windows)]
    use super::reading::{registered, running};
    use super::*;
    use crate::event::Kind;
    use crate::sources::Source;
    use serde_json::Map;
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    // Only asks Windows for the list, which starts nothing.
    #[cfg(windows)]
    #[test]
    #[ignore = "reads this computer's WSL"]
    fn lists_this_computers_running_distributions() {
        println!("registered: {}, running: {:?}", registered(), running());
    }

    #[cfg(windows)]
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
    fn a_distribution_is_read_only_while_listed_and_what_was_written_meanwhile_is_kept() {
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
        assert!(stopped.found.is_empty(), "not in the list, not read");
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
    fn only_a_wsl_that_opens_the_distribution_counts_as_using_it() {
        let uses = |line: &str| uses(&line.split(' ').map(str::to_string).collect::<Vec<_>>(), "Ubuntu", Some("Ubuntu"));
        for yes in ["wsl.exe", "wsl ~", "wsl -d ubuntu", "wsl.exe --distribution Ubuntu --cd /x -e bash", "wsl ls -d Debian"] {
            assert!(uses(yes), "{yes}");
        }
        for no in ["wsl -d docker-desktop -u root -e wsl-bootstrap", "wsl -d Debian", "wsl --list --running --quiet", "wsl --shutdown", "wsl -t Ubuntu"] {
            assert!(!uses(no), "{no}");
        }
        assert!(!super::reading::uses(&[], "Ubuntu", Some("Ubuntu")), "a command line that can't be read");
        assert!(!super::reading::uses(&["wsl".into()], "Ubuntu", None));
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

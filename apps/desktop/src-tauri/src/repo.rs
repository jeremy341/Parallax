//! What is known about a project's folder on this computer: the tracker notes which folder each project was seen in
//! (`project-ids.json`), and git answers for the branch and the newest commit. Reads only, and only for folders the
//! tracker has not been told to leave alone.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

/// A repository's own settings can tell git to run programs. Given here, these win over every config file.
const NO_PROGRAMS: [&str; 4] = [
    "core.fsmonitor=false",
    "core.hooksPath=/dev/null",
    "core.virtualFilesystem=",
    "log.showSignature=false",
];
const MOST_OUTPUT: u64 = 4 * 1024 * 1024;

#[derive(Deserialize)]
struct Seen {
    id: String,
    at: f64,
}

#[derive(Deserialize, Default)]
struct Excluded {
    #[serde(default)]
    roots: Vec<PathBuf>,
}

/// The folder each project was last seen in. Folders that are gone or excluded are left out.
pub(crate) fn roots(data_dir: &Path) -> HashMap<String, PathBuf> {
    let seen: HashMap<String, Seen> = fs::read(data_dir.join("project-ids.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    // A list that cannot be read excludes everything, as the tracker does.
    let excluded: Option<Excluded> = match fs::read(data_dir.join("exclusions.json")) {
        Ok(bytes) => serde_json::from_slice(&bytes).ok(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(Excluded::default()),
        Err(_) => None,
    };
    let Some(excluded) = excluded else {
        return HashMap::new();
    };
    let mut newest: HashMap<String, (f64, PathBuf)> = HashMap::new();
    for (root, seen) in seen {
        let root = PathBuf::from(root);
        if !root.is_dir() || excluded.roots.iter().any(|out| root.starts_with(out)) {
            continue;
        }
        let held = newest.entry(seen.id).or_insert((seen.at, root.clone()));
        if seen.at > held.0 {
            *held = (seen.at, root);
        }
    }
    newest
        .into_iter()
        .map(|(id, (_, root))| (id, root))
        .collect()
}

/// What `git` prints in `root`, if it runs and succeeds.
pub(crate) fn git(root: &Path, args: &[&str]) -> Option<String> {
    let mut command = Command::new("git");
    for setting in NO_PROGRAMS {
        command.args(["-c", setting]);
    }
    command
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().ok()?;
    let mut out = Vec::new();
    child
        .stdout
        .take()?
        .take(MOST_OUTPUT)
        .read_to_end(&mut out)
        .ok()?;
    let ok = child.wait().ok()?.success();
    ok.then(|| String::from_utf8_lossy(&out).trim().to_string())
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct About {
    pub branch: Option<String>,
    /// The short id and the subject of the newest commit.
    pub commit: Option<String>,
    pub subject: Option<String>,
}

pub(crate) fn about(root: &Path) -> About {
    // A branch with no commit yet has a name and no head; a detached head has a commit and no name.
    let branch =
        git(root, &["symbolic-ref", "--short", "-q", "HEAD"]).filter(|name| !name.is_empty());
    let head = git(root, &["log", "-1", "--format=%h%x00%s"]);
    let (commit, subject) = head
        .as_deref()
        .and_then(|line| line.split_once('\0'))
        .map_or((None, None), |(id, subject)| {
            let subject: String = subject.chars().take(200).collect();
            (Some(id.to_string()), Some(subject))
        });
    About {
        branch,
        commit,
        subject,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(root: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .unwrap();
        assert!(ok.status.success(), "{args:?}: {ok:?}");
    }

    #[test]
    fn the_newest_folder_of_a_project_is_used_and_an_excluded_one_is_not() {
        let dir = std::env::temp_dir().join(format!("parallax-repo-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (old, new, hidden) = (dir.join("old"), dir.join("new"), dir.join("hidden"));
        for folder in [&old, &new, &hidden] {
            fs::create_dir_all(folder).unwrap();
        }
        let seen = serde_json::json!({
            old.to_string_lossy(): { "id": "o/app", "at": 1.0 },
            new.to_string_lossy(): { "id": "o/app", "at": 2.0 },
            hidden.to_string_lossy(): { "id": "o/secret", "at": 2.0 },
            dir.join("gone").to_string_lossy(): { "id": "o/gone", "at": 3.0 },
        });
        fs::write(dir.join("project-ids.json"), seen.to_string()).unwrap();
        fs::write(
            dir.join("exclusions.json"),
            serde_json::json!({ "roots": [hidden] }).to_string(),
        )
        .unwrap();
        let found = roots(&dir);
        assert_eq!(found.len(), 1);
        assert_eq!(found["o/app"], new);
        fs::write(dir.join("exclusions.json"), "{ nope").unwrap();
        assert!(roots(&dir).is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn branch_and_newest_commit_are_read_from_a_repository() {
        let dir = std::env::temp_dir().join(format!("parallax-about-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        run(&dir, &["init", "-q", "-b", "trunk"]);
        let empty = about(&dir);
        assert_eq!(
            (empty.branch.as_deref(), empty.commit),
            (Some("trunk"), None)
        );
        fs::write(dir.join("a.txt"), "a").unwrap();
        run(&dir, &["add", "a.txt"]);
        run(
            &dir,
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.invalid",
                "commit",
                "-q",
                "-m",
                "Add a",
            ],
        );
        let now = about(&dir);
        assert_eq!(now.subject.as_deref(), Some("Add a"));
        assert!(now.commit.is_some_and(|id| id.len() >= 4));
        assert_eq!(about(&dir.join("nowhere")), About::default());
        let _ = fs::remove_dir_all(dir);
    }
}

//! Content-free file identities. The local random key never enters an event or upload.
//! This preserves equality checks within an installation without publishing guessable filenames.
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;

use crate::event::{Event, Kind};
use anyhow::{bail, Context, Result};

pub const FILE_ID_PREFIX: &str = "file:v1:";
const KEY_FILE: &str = "file-identity-key-v1";

/// Deliberately does not implement Debug or Serialize: the key is private local state.
pub struct FileIds {
    key: [u8; 32],
}

pub fn is_file_id(value: &str) -> bool {
    value.strip_prefix(FILE_ID_PREFIX).is_some_and(|s| {
        s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}
impl FileIds {
    pub fn open(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir).context("creating private file identity directory")?;
        let path = dir.join(KEY_FILE);
        if !path.exists() {
            let mut key = [0u8; 32];
            let mut nonce = [0u8; 16];
            getrandom::fill(&mut key)
                .map_err(|e| anyhow::anyhow!("generating private file identity key: {e}"))?;
            getrandom::fill(&mut nonce).map_err(|e| {
                anyhow::anyhow!("generating private file identity temporary name: {e}")
            })?;
            let suffix: String = nonce.iter().map(|b| format!("{b:02x}")).collect();
            let temporary = dir.join(format!("file-identity-key-v1-{suffix}.tmp"));
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let created = (|| -> Result<()> {
                let mut file = options
                    .open(&temporary)
                    .context("creating private file identity key")?;
                file.write_all(&key)
                    .context("saving private file identity key")?;
                file.sync_all()
                    .context("saving private file identity key")?;
                // Publish a complete key without replacing another process's winner. A hard link
                // is atomic on the supported desktop filesystems; failures stop capture safely.
                match fs::hard_link(&temporary, &path) {
                    Ok(()) => Ok(()),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
                    Err(e) => Err(e).context("publishing private file identity key"),
                }
            })();
            let _ = fs::remove_file(&temporary);
            created?;
        }
        let meta = fs::symlink_metadata(&path).context("reading private file identity key")?;
        if !meta.is_file() || meta.len() != 32 {
            bail!("private file identity key is invalid; capture stopped rather than recording file paths");
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if meta.permissions().mode() & 0o077 != 0 {
                bail!("private file identity key must be readable only by its owner (mode 0600)");
            }
        }
        let mut key = [0u8; 32];
        fs::File::open(path)?.read_exact(&mut key)?;
        Ok(Self { key })
    }
    pub fn identify(&self, path: &str) -> String {
        if is_file_id(path) {
            return path.to_string();
        }
        let mut hasher = blake3::Hasher::new_keyed(&self.key);
        hasher.update(b"parallax-file-identity-v1\0");
        hasher.update(path.as_bytes());
        format!("{FILE_ID_PREFIX}{}", hasher.finalize().to_hex())
    }
    /// Must run before sealing. Never modify an event already stored in a signed/hash-chained log.
    pub fn protect(&self, event: &mut Event) {
        match &mut event.kind {
            Kind::FileSave { paths, .. } => {
                for p in paths {
                    *p = self.identify(p);
                }
            }
            Kind::Commit { changes, .. } | Kind::Diff { changes, .. } => {
                for change in changes {
                    change.path = self.identify(&change.path);
                }
            }
            Kind::AgentEdit { path, .. } => *path = self.identify(path),
            Kind::Heartbeat { path, .. } | Kind::AiHeartbeat { path, .. } => {
                if let Some(p) = path {
                    *p = self.identify(p);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{verify_chain, FileChange, GENESIS};
    fn dir(label: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!(
            "parallax-private-files-{label}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&p);
        p
    }
    #[test]
    fn identities_persist_are_keyed_and_are_not_plain_path_hashes() {
        let a = dir("a");
        let b = dir("b");
        let first = FileIds::open(&a).unwrap();
        let id = first.identify("private-client/medical_notes.txt");
        assert!(is_file_id(&id));
        assert!(!id.contains("medical"));
        assert_ne!(
            id,
            format!(
                "{FILE_ID_PREFIX}{}",
                blake3::hash(b"private-client/medical_notes.txt").to_hex()
            )
        );
        assert_eq!(
            FileIds::open(&a)
                .unwrap()
                .identify("private-client/medical_notes.txt"),
            id
        );
        assert_ne!(
            FileIds::open(&b)
                .unwrap()
                .identify("private-client/medical_notes.txt"),
            id
        );
        assert_eq!(first.identify(&id), id);
        fs::remove_dir_all(a).unwrap();
        fs::remove_dir_all(b).unwrap();
    }
    #[test]
    fn every_path_field_is_protected_before_chain_sealing() {
        let dir = dir("fields");
        let ids = FileIds::open(&dir).unwrap();
        let secret = "SECRET_FILE_NAME/person_name.env";
        let changes = vec![FileChange {
            path: secret.into(),
            added: 2,
            removed: 1,
        }];
        let kinds = vec![
            Kind::FileSave {
                count: 1,
                paths: vec![secret.into()],
            },
            Kind::Commit {
                sha: "a".repeat(40),
                files: 1,
                added: 2,
                removed: 1,
                authored: None,
                committed: None,
                via: None,
                changes: changes.clone(),
                replaces: None,
            },
            Kind::Diff {
                files: 1,
                added: 2,
                removed: 1,
                changes,
            },
            Kind::AgentEdit {
                session: "s".into(),
                path: secret.into(),
                added: 1,
                removed: 0,
            },
            Kind::Heartbeat {
                at: 1.,
                editor: None,
                language: None,
                category: None,
                path: Some(secret.into()),
                write: true,
                ai_lines: None,
                human_lines: None,
            },
            Kind::AiHeartbeat {
                at: 1.,
                sent: false,
                agent: None,
                path: Some(secret.into()),
                language: None,
                write: false,
                ai_lines: None,
            },
        ];
        let mut previous = GENESIS.to_string();
        let mut lines = vec![];
        for kind in kinds {
            let mut e = Event::new(1., Some("project".into()), kind);
            ids.protect(&mut e);
            e.seal(&previous);
            previous = e.hash.clone();
            let line = serde_json::to_string(&e).unwrap();
            assert!(!line.contains("SECRET_FILE_NAME"));
            assert!(!line.contains("person_name"));
            assert!(line.contains(&ids.identify(secret)));
            lines.push(line);
        }
        verify_chain(lines.iter().map(String::as_str), Some(GENESIS)).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn corrupt_key_fails_closed() {
        let dir = dir("corrupt");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(KEY_FILE), b"torn key").unwrap();
        assert!(FileIds::open(&dir).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn concurrent_first_open_publishes_one_complete_key() {
        let path = dir("concurrent");
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(8));
        let workers: Vec<_> = (0..8)
            .map(|_| {
                let path = path.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    FileIds::open(&path).unwrap().identify("one-file.rs")
                })
            })
            .collect();
        let ids: Vec<_> = workers.into_iter().map(|w| w.join().unwrap()).collect();
        assert!(ids.iter().all(|id| id == &ids[0]));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(path.join(KEY_FILE))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
        assert_eq!(fs::read_dir(&path).unwrap().count(), 1);
        fs::remove_dir_all(path).unwrap();
    }
}

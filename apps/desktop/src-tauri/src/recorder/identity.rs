//! Names for this computer, this start of the app and what is captured, that say nothing about any of them.
//!
//! They are hashes salted with random bytes that stay on this computer, sealed like the footage. Without the salt a
//! hash of a screen's device path could be looked up by trying every path there is.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::seal::Seal;

const FILE: &str = "identity";

pub struct Identity {
    salt: Vec<u8>,
}

impl Identity {
    /// Made the first time capture is turned on. If it no longer opens there is a new one, and with it another device.
    pub fn load(root: &Path, seal: Seal) -> io::Result<Self> {
        let path = root.join(FILE);
        let sealed = fs::read(&path).unwrap_or_default();
        if let Ok(salt) = (seal.open)(&sealed, FILE) {
            return Ok(Self { salt });
        }
        let salt = [Uuid::new_v4().into_bytes(), Uuid::new_v4().into_bytes()].concat();
        fs::create_dir_all(root)?;
        let new = root.join("identity.tmp");
        let mut file = File::create(&new)?;
        file.write_all(&(seal.close)(&salt, FILE)?)?;
        file.sync_data()?;
        drop(file);
        fs::rename(new, path)?;
        Ok(Self { salt })
    }

    pub fn device(&self) -> String {
        self.name(&["device"])
    }

    /// A screen keeps its name. A window has one only until the app or the computer starts again, because Windows hands
    /// its handle and process number out again.
    pub fn surface(&self, source: &str, boot_id: &str) -> String {
        if source.starts_with("screen:") {
            self.name(&["surface", source])
        } else {
            self.name(&["surface", boot_id, source])
        }
    }

    fn name(&self, what: &[&str]) -> String {
        let mut hash = Sha256::new_with_prefix(&self.salt);
        for part in what {
            hash.update([0]);
            hash.update(part);
        }
        let mut name = hex(&hash.finalize());
        name.truncate(32);
        name
    }
}

pub fn new_boot_id() -> String {
    Uuid::new_v4().simple().to_string()
}

/// `sha256:` and the hash, the way submission packets write it
pub fn digest(bytes: &[u8]) -> String {
    format!("sha256:{}", hex(&Sha256::digest(bytes)))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_digest_is_the_known_sha256() {
        assert_eq!(
            digest(b"abc"),
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn names_stay_the_same_here_and_differ_elsewhere() {
        let root = |name: &str| {
            let id = std::process::id();
            std::env::temp_dir().join(format!("parallax-identity-{name}-{id}"))
        };
        let plain = Seal {
            close: |bytes, _| Ok(bytes.to_vec()),
            open: |bytes, _| {
                let known = !bytes.is_empty() && bytes != b"damaged";
                known
                    .then(|| bytes.to_vec())
                    .ok_or_else(|| io::ErrorKind::InvalidData.into())
            },
        };
        let (here, there) = (root("here"), root("there"));
        for dir in [&here, &there] {
            let _ = fs::remove_dir_all(dir);
        }
        let first = Identity::load(&here, plain).unwrap();
        let again = Identity::load(&here, plain).unwrap();
        let other = Identity::load(&there, plain).unwrap();
        assert_eq!(first.device(), again.device());
        assert_ne!(first.device(), other.device());

        let (screen, window) = ("screen:\\\\?\\DISPLAY#A", "window:1:2");
        assert_eq!(first.surface(screen, "a"), again.surface(screen, "b"));
        assert_ne!(first.surface(screen, "a"), other.surface(screen, "a"));
        assert_eq!(first.surface(window, "a"), again.surface(window, "a"));
        assert_ne!(first.surface(window, "a"), first.surface(window, "b"));

        fs::write(here.join(FILE), b"damaged").unwrap();
        assert_ne!(
            Identity::load(&here, plain).unwrap().device(),
            first.device()
        );
        for dir in [here, there] {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

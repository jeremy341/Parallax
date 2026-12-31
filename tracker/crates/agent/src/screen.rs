//! Text on screen (tracker/docs/screen-reading.md): the salt behind block keys, the bounds on a report, and what each
//! kind of window was last written as having in front.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use parallax_core::account::{atomic_write_private, enforce_owner_only};
use parallax_core::event::{TextBlock, TEXT_BLOCKS_MAX, TEXT_BLOCK_WORDS_MAX, TEXT_KEY_LEN};
use parallax_core::local_auth;

use crate::diag::diag;

/// Never uploaded, logged or answered by any call: without it a key says nothing about which file or page it was.
const SALT_FILE: &str = "screen-text.salt";
/// `loopback::random_state`: 24 random bytes.
const SALT_LEN: usize = 32;

/// Changes of what is in front written at once, and then one per `REFILL_SECS`.
const BURST: f64 = 30.0;
const REFILL_SECS: f64 = 2.0;

pub struct Salt {
    dir: Option<PathBuf>,
    value: Mutex<Option<String>>,
    // Said once: every report tries again.
    warned: AtomicBool,
}

impl Salt {
    /// Without a folder there is no salt, and so no text is recorded.
    pub fn new(dir: Option<PathBuf>) -> Salt {
        Salt { dir, value: Mutex::new(None), warned: AtomicBool::new(false) }
    }

    /// Read, or made the first time. None while it can't be read or stored; a file that is there but wrong is left alone.
    fn get(&self) -> Option<String> {
        let mut value = self.value.lock().ok()?;
        if value.is_none() {
            match load_or_make(&self.dir.as_ref()?.join(SALT_FILE)) {
                Ok(salt) => *value = Some(salt),
                Err(e) if !self.warned.swap(true, Ordering::Relaxed) => diag!("parallaxd: recording no text on screen, its salt can't be read or stored: {e}"),
                Err(_) => {}
            }
        }
        value.clone()
    }

    pub fn ready(&self) -> bool {
        self.get().is_some()
    }

    /// The key of a part of something: the same every time, on this computer only.
    fn key(&self, what: &str, name: &[u8], part: &str) -> Option<String> {
        let salt = self.get()?;
        // Neither the salt, `what` nor `part` can hold the separator, so no two inputs run together.
        let input = [salt.as_bytes(), what.as_bytes(), name, part.as_bytes()].join(&0u8);
        Some(local_auth::digest(&input)[..TEXT_KEY_LEN].to_string())
    }

    /// Block `at` of the file at `path`, which has to be canonical so every editor names it alike.
    pub fn file_block(&self, path: &Path, at: u32) -> Option<String> {
        self.key("file", path.as_os_str().as_encoded_bytes(), &at.to_string())
    }

    /// The browser extension's own key, hashed again.
    pub fn page_block(&self, key: &str) -> Option<String> {
        self.key("page", key.as_bytes(), "")
    }
}

fn load_or_make(path: &Path) -> std::io::Result<String> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => {
            enforce_owner_only(path)?;
            let salt = fs::read_to_string(path)?;
            let well_formed = salt.len() == SALT_LEN && salt.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
            well_formed.then_some(salt).ok_or_else(|| std::io::Error::new(ErrorKind::InvalidData, "it is not a salt"))
        }
        Ok(_) => Err(std::io::Error::new(ErrorKind::InvalidData, "it is not a file")),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let salt = parallax_core::loopback::random_state().map_err(std::io::Error::other)?;
            atomic_write_private(path, salt.as_bytes())?;
            Ok(salt)
        }
        Err(e) => Err(e),
    }
}

/// What one report may say: each block once, at most `TEXT_BLOCKS_MAX` of them (the rest are dropped), none without
/// words (dropped) and none with more than `TEXT_BLOCK_WORDS_MAX` (cut to it).
pub fn bounded(blocks: impl IntoIterator<Item = TextBlock>) -> Vec<TextBlock> {
    let mut out: Vec<TextBlock> = Vec::new();
    for mut block in blocks {
        if out.len() == TEXT_BLOCKS_MAX {
            break;
        }
        if block.words == 0 || out.iter().any(|b| b.key == block.key) {
            continue;
        }
        block.words = block.words.min(TEXT_BLOCK_WORDS_MAX);
        out.push(block);
    }
    out
}

/// What the log last said is in front in one kind of window.
pub struct Front {
    blocks: Vec<TextBlock>,
    tokens: f64,
    filled: Instant,
}

impl Default for Front {
    fn default() -> Front {
        Front { blocks: Vec::new(), tokens: BURST, filled: Instant::now() }
    }
}

impl Front {
    /// What to write for a report of `blocks`, if anything. Past the rate limit the text in front is written as gone
    /// instead, so the log never goes on showing what may not be on screen any more.
    pub fn report(&mut self, mut blocks: Vec<TextBlock>, now: Instant) -> Option<Vec<TextBlock>> {
        if blocks == self.blocks {
            return None;
        }
        if !blocks.is_empty() {
            self.tokens = (self.tokens + now.saturating_duration_since(self.filled).as_secs_f64() / REFILL_SECS).min(BURST);
            self.filled = now;
            if self.tokens < 1.0 {
                blocks.clear();
                if self.blocks.is_empty() {
                    return None;
                }
            } else {
                self.tokens -= 1.0;
            }
        }
        self.blocks.clone_from(&blocks);
        Some(blocks)
    }

    /// Forgets what is in front. True when something was.
    pub fn leave(&mut self) -> bool {
        !std::mem::take(&mut self.blocks).is_empty()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn block(key: &str, words: u32) -> TextBlock {
        TextBlock { key: key.into(), words }
    }

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("parallax-screen-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_salt_is_made_once_and_keys_stay_the_same_over_a_restart() {
        let data = dir("salt");
        let file = data.join("a.rs");
        let first = Salt::new(Some(data.clone()));
        let key = first.file_block(&file, 3).unwrap();
        assert_eq!(key.len(), TEXT_KEY_LEN);
        assert!(key.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
        let salt = fs::read_to_string(data.join(SALT_FILE)).unwrap();
        let again = Salt::new(Some(data.clone()));
        assert_eq!(again.file_block(&file, 3).unwrap(), key);
        assert_eq!(fs::read_to_string(data.join(SALT_FILE)).unwrap(), salt);
        assert_ne!(again.file_block(&file, 4).unwrap(), key);
        assert_ne!(again.page_block("0123456789abcdef").unwrap(), "0123456789abcdef");
        let other = Salt::new(Some(dir("salt-other")));
        assert_ne!(other.file_block(&file, 3).unwrap(), key, "another computer, another key");
        let _ = fs::remove_dir_all(data);
    }

    #[test]
    fn no_text_without_a_salt_that_can_be_read_or_stored() {
        assert_eq!(Salt::new(None).page_block("a"), None);
        let data = dir("salt-broken");
        fs::write(data.join(SALT_FILE), "short").unwrap();
        assert_eq!(Salt::new(Some(data.clone())).page_block("a"), None);
        assert_eq!(fs::read_to_string(data.join(SALT_FILE)).unwrap(), "short", "left as it was");
        fs::remove_file(data.join(SALT_FILE)).unwrap();
        fs::create_dir(data.join(SALT_FILE)).unwrap();
        assert_eq!(Salt::new(Some(data.clone())).page_block("a"), None);
        // A folder that is a file can hold no salt.
        fs::write(data.join("plain"), "").unwrap();
        assert_eq!(Salt::new(Some(data.join("plain"))).page_block("a"), None);
        let _ = fs::remove_dir_all(data);
    }

    #[test]
    fn a_report_is_bounded() {
        let many = (0..100).map(|i| block(&format!("{i:016x}"), 1));
        assert_eq!(bounded(many).len(), TEXT_BLOCKS_MAX);
        let got = bounded([block("a", 0), block("b", 1000), block("b", 2), block("c", 5)]);
        assert_eq!(got, [block("b", TEXT_BLOCK_WORDS_MAX), block("c", 5)]);
    }

    #[test]
    fn the_same_is_not_written_twice_and_a_flood_ends_with_nothing_in_front() {
        let mut front = Front::default();
        let start = Instant::now();
        assert_eq!(front.report(vec![], start), None, "nothing was in front");
        assert_eq!(front.report(vec![block("a", 1)], start), Some(vec![block("a", 1)]));
        assert_eq!(front.report(vec![block("a", 1)], start), None);
        let written = (0..1000).filter_map(|i| front.report(vec![block(&i.to_string(), 1)], start)).collect::<Vec<_>>();
        assert!(written.len() <= BURST as usize + 1, "{}", written.len());
        assert_eq!(written.last(), Some(&vec![]), "what was in front is taken back once the limit is reached");
        let later = start + Duration::from_secs_f64(REFILL_SECS);
        assert_eq!(front.report(vec![block("z", 1)], later), Some(vec![block("z", 1)]));
        assert!(front.leave());
        assert!(!front.leave());
        assert_eq!(front.report(vec![block("z", 1)], later + Duration::from_secs(60)), Some(vec![block("z", 1)]));
    }
}

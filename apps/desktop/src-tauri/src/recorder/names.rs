//! Names of the recorder's files and folders. They are times, so they say nothing about what was captured.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chrono::{Local, TimeZone};

/// Ids also come from the page, so they may never lead out of their folder.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit() || b == b'-')
}

/// Creates a file or folder named after the time, with a number behind it if that is taken.
pub fn new_name(
    folder: &Path,
    at_ms: i64,
    ending: &str,
    create: impl Fn(&Path) -> io::Result<()>,
) -> io::Result<(String, PathBuf)> {
    fs::create_dir_all(folder)?;
    let stamp = stamp(at_ms);
    let mut id = stamp.clone();
    let mut n = 1;
    loop {
        let path = folder.join(format!("{id}{ending}"));
        match create(&path) {
            Ok(()) => return Ok((id, path)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                n += 1;
                id = format!("{stamp}-{n}");
            }
            Err(error) => return Err(error),
        }
    }
}

/// A name after the time that is not `taken`, for what the writer creates later.
pub fn free_name(at_ms: i64, taken: impl Fn(&str) -> bool) -> String {
    let stamp = stamp(at_ms);
    let mut id = stamp.clone();
    let mut n = 1;
    while taken(&id) {
        n += 1;
        id = format!("{stamp}-{n}");
    }
    id
}

fn stamp(at_ms: i64) -> String {
    Local
        .timestamp_millis_opt(at_ms)
        .single()
        .map(|at| at.format("%Y%m%d-%H%M%S").to_string())
        .unwrap_or_else(|| at_ms.unsigned_abs().to_string())
}

/// Name and path of everything in a folder. Nothing if there is no such folder.
pub fn children(folder: &Path) -> Vec<(String, PathBuf)> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|file| Some((file.file_name().into_string().ok()?, file.path())))
        .collect()
}

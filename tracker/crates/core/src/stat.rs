//! A file's size and last write, for the pollers that look at thousands of files every few seconds.
//!
//! On Windows `std::fs::metadata` opens and closes a handle, which costs several times more than asking for the
//! attributes (and wakes virus scanners). The sizes a folder listing gives are no substitute: they stay behind while a
//! writer keeps the file open, the attributes don't.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stat {
    pub len: u64,
    /// Unix seconds, 0 when unknown.
    pub mtime: f64,
}

fn from_std(path: &Path) -> Option<Stat> {
    std::fs::metadata(path).ok().map(|m| of(&m))
}

pub(crate) fn of(m: &std::fs::Metadata) -> Stat {
    let mtime = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0.0, |d| d.as_secs_f64());
    Stat { len: m.len(), mtime }
}

#[cfg(not(windows))]
pub(crate) fn stat(path: &Path) -> Option<Stat> {
    from_std(path)
}

#[cfg(windows)]
pub(crate) fn stat(path: &Path) -> Option<Stat> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileAttributesExW, GetFileExInfoStandard, FILE_ATTRIBUTE_REPARSE_POINT, WIN32_FILE_ATTRIBUTE_DATA,
    };
    // std adds the prefix long paths need, so those go its way.
    const SHORT: usize = 240;
    // 100ns ticks from 1601 to 1970.
    const EPOCH: u64 = 116_444_736_000_000_000;
    let mut wide = [0u16; SHORT + 1];
    for (n, unit) in path.as_os_str().encode_wide().enumerate() {
        if n == SHORT || unit == 0 {
            return from_std(path);
        }
        wide[n] = unit;
    }
    let mut data = WIN32_FILE_ATTRIBUTE_DATA::default();
    // SAFETY: `wide` is NUL-terminated and `data` is the structure this information level writes.
    if unsafe { GetFileAttributesExW(wide.as_ptr(), GetFileExInfoStandard, (&mut data as *mut WIN32_FILE_ATTRIBUTE_DATA).cast()) } == 0 {
        // SAFETY: reads this thread's last error.
        return match unsafe { GetLastError() } {
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => None,
            _ => from_std(path),
        };
    }
    // A link says nothing about what it points at.
    if data.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return from_std(path);
    }
    let join = |high: u32, low: u32| (u64::from(high) << 32) | u64::from(low);
    let ticks = join(data.ftLastWriteTime.dwHighDateTime, data.ftLastWriteTime.dwLowDateTime);
    let mtime = ticks.checked_sub(EPOCH).map_or(0.0, |t| {
        std::time::Duration::new(t / 10_000_000, (t % 10_000_000) as u32 * 100).as_secs_f64()
    });
    Some(Stat { len: join(data.nFileSizeHigh, data.nFileSizeLow), mtime })
}

pub(crate) fn exists(path: &Path) -> bool {
    stat(path).is_some()
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn says_what_std_says_and_sees_writes_through_an_open_handle() {
        let dir = std::env::temp_dir().join(format!("parallax-stat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let deep = dir.join("d".repeat(120)).join("e".repeat(120));
        std::fs::create_dir_all(&deep).unwrap();
        for path in [dir.join("a é.jsonl"), deep.join("long.jsonl")] {
            assert_eq!(stat(&path), None);
            let mut f = std::fs::File::create(&path).unwrap();
            for i in 1..4u64 {
                f.write_all(b"line\n").unwrap();
                assert_eq!(stat(&path).map(|s| s.len), Some(i * 5), "{}", path.display());
            }
            drop(f);
            assert_eq!(stat(&path), from_std(&path));
        }
        assert_eq!(stat(&dir).map(|s| s.mtime), from_std(&dir).map(|s| s.mtime));
        assert!(!exists(&dir.join("none").join("none")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

//! One folder watched per call, not its subfolders.
//!
//! Windows has its own watcher here. notify's takes two handles for every folder and wakes ten times a second, and
//! drops what overflows its buffer. This one takes one handle, sleeps until something changes, reports the same events
//! and looks through a folder that overflowed.

#[cfg(not(windows))]
pub(crate) use other::DirWatcher;
#[cfg(windows)]
pub(crate) use windows::DirWatcher;

#[cfg(not(windows))]
mod other {
    use std::path::Path;

    use notify::{RecommendedWatcher, RecursiveMode, Watcher};

    pub(crate) struct DirWatcher(RecommendedWatcher);

    impl DirWatcher {
        pub(crate) fn new(mut handler: impl FnMut(notify::Event) + Send + 'static) -> Option<DirWatcher> {
            let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
                if let Ok(ev) = res {
                    handler(ev);
                }
            });
            watcher.ok().map(DirWatcher)
        }

        pub(crate) fn add(&mut self, dir: &Path) {
            let _ = self.0.watch(dir, RecursiveMode::NonRecursive);
        }

        pub(crate) fn remove(&mut self, dir: &Path) {
            let _ = self.0.unwatch(dir);
        }
    }
}

#[cfg(windows)]
mod windows {
    use std::collections::hash_map::Entry;
    use std::collections::HashMap;
    use std::ffi::OsString;
    use std::mem::offset_of;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::{Path, PathBuf};
    use std::ptr;
    use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
    use std::thread::{self, JoinHandle};

    use notify::event::{CreateKind, EventKind, ModifyKind, RemoveKind, RenameMode};
    use notify::Event;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ACCESS_DENIED, ERROR_NOTIFY_ENUM_DIR, HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, ReadDirectoryChangesW, FILE_ACTION_ADDED, FILE_ACTION_MODIFIED, FILE_ACTION_REMOVED,
        FILE_ACTION_RENAMED_NEW_NAME, FILE_ACTION_RENAMED_OLD_NAME, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED,
        FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_CREATION, FILE_NOTIFY_CHANGE_DIR_NAME,
        FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SECURITY,
        FILE_NOTIFY_CHANGE_SIZE, FILE_NOTIFY_INFORMATION, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
        OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::{
        CancelIoEx, CreateIoCompletionPort, GetQueuedCompletionStatus, PostQueuedCompletionStatus, OVERLAPPED,
    };

    // 16 KiB, as notify has: with less, a burst overflows sooner, and a file moved in with an old time is then missed.
    const WORDS: usize = 4096;
    // The completion key commands arrive under; folders are numbered from 1.
    const COMMAND: usize = 0;

    enum Cmd {
        Add(PathBuf, SyncSender<()>),
        Remove(PathBuf),
        Stop,
    }

    pub(crate) struct DirWatcher {
        port: usize,
        cmds: Sender<Cmd>,
        thread: Option<JoinHandle<()>>,
    }

    impl DirWatcher {
        pub(crate) fn new(handler: impl FnMut(Event) + Send + 'static) -> Option<DirWatcher> {
            // SAFETY: no arguments point anywhere; this only creates a port.
            let port = unsafe { CreateIoCompletionPort(INVALID_HANDLE_VALUE, ptr::null_mut(), 0, 1) };
            if port.is_null() {
                return None;
            }
            let port = port as usize;
            let (cmds, rx) = mpsc::channel();
            let thread = thread::Builder::new().name("watch".into()).spawn(move || run(port as HANDLE, rx, handler)).ok()?;
            Some(DirWatcher { port, cmds, thread: Some(thread) })
        }

        fn send(&self, cmd: Cmd) {
            if self.cmds.send(cmd).is_ok() {
                // SAFETY: the port stays open while the thread lives, and a command needs no overlapped structure.
                unsafe { PostQueuedCompletionStatus(self.port as HANDLE, 0, COMMAND, ptr::null()) };
            }
        }

        /// Watched by the time this returns. A folder that cannot be opened is left out.
        pub(crate) fn add(&mut self, dir: &Path) {
            let (done, answer) = mpsc::sync_channel(1);
            self.send(Cmd::Add(dir.to_path_buf(), done));
            let _ = answer.recv();
        }

        pub(crate) fn remove(&mut self, dir: &Path) {
            self.send(Cmd::Remove(dir.to_path_buf()));
        }
    }

    impl Drop for DirWatcher {
        fn drop(&mut self) {
            self.send(Cmd::Stop);
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }

    // The kernel writes into `overlapped` and `buffer` until the read's completion is taken off the port, so a `Dir`
    // with a read under way is only freed then.
    struct Dir {
        overlapped: OVERLAPPED,
        buffer: [u32; WORDS],
        handle: HANDLE,
        path: PathBuf,
        closed: bool,
    }

    /// # Safety
    /// `dir` is live, its handle open, and no read of it under way.
    unsafe fn read(dir: *mut Dir) -> bool {
        let filter = FILE_NOTIFY_CHANGE_FILE_NAME
            | FILE_NOTIFY_CHANGE_DIR_NAME
            | FILE_NOTIFY_CHANGE_ATTRIBUTES
            | FILE_NOTIFY_CHANGE_SIZE
            | FILE_NOTIFY_CHANGE_LAST_WRITE
            | FILE_NOTIFY_CHANGE_CREATION
            | FILE_NOTIFY_CHANGE_SECURITY;
        ptr::write(&raw mut (*dir).overlapped, std::mem::zeroed());
        ReadDirectoryChangesW(
            (*dir).handle,
            (&raw mut (*dir).buffer).cast(),
            size_of::<[u32; WORDS]>() as u32,
            0,
            filter,
            ptr::null_mut(),
            &raw mut (*dir).overlapped,
            None,
        ) != 0
    }

    fn open(port: HANDLE, key: usize, path: PathBuf) -> Option<*mut Dir> {
        let name: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: `name` ends in a zero and outlives the call.
        let handle = unsafe {
            CreateFileW(
                name.as_ptr(),
                FILE_LIST_DIRECTORY,
                FILE_SHARE_READ | FILE_SHARE_DELETE | FILE_SHARE_WRITE,
                ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return None;
        }
        // SAFETY: both handles are open.
        if unsafe { CreateIoCompletionPort(handle, port, key, 0) }.is_null() {
            // SAFETY: opened above and not used again.
            unsafe { CloseHandle(handle) };
            return None;
        }
        let dir = Box::into_raw(Box::new(Dir {
            // SAFETY: all zeroes is an OVERLAPPED that has not been used.
            overlapped: unsafe { std::mem::zeroed() },
            buffer: [0; WORDS],
            handle,
            path,
            closed: false,
        }));
        // SAFETY: just made, and nothing is reading it.
        unsafe {
            if !read(dir) {
                CloseHandle(handle);
                drop(Box::from_raw(dir));
                return None;
            }
        }
        Some(dir)
    }

    /// Stops the read under way. Its completion still arrives, and frees the folder.
    ///
    /// # Safety
    /// `dir` is live and not closed yet.
    unsafe fn close(dir: *mut Dir) {
        (*dir).closed = true;
        CancelIoEx((*dir).handle, ptr::null());
        CloseHandle((*dir).handle);
    }

    fn run(port: HANDLE, rx: Receiver<Cmd>, mut handler: impl FnMut(Event)) {
        // Every folder with a read under way, closed ones included until their completion arrives.
        let mut reading: HashMap<usize, *mut Dir> = HashMap::new();
        let mut watched: HashMap<PathBuf, usize> = HashMap::new();
        let mut next = COMMAND;
        let mut stopping = false;
        while !(stopping && reading.is_empty()) {
            let (mut len, mut key) = (0u32, 0usize);
            let mut overlapped: *mut OVERLAPPED = ptr::null_mut();
            // SAFETY: all three are valid for writes.
            let ok = unsafe { GetQueuedCompletionStatus(port, &mut len, &mut key, &mut overlapped, u32::MAX) } != 0;
            // SAFETY: reads the error of the call just made.
            let error = if ok { 0 } else { unsafe { GetLastError() } };
            if !ok && overlapped.is_null() {
                // The port itself failed. What is still being read is leaked: the kernel may yet write into it.
                return;
            }
            if key == COMMAND {
                while let Ok(cmd) = rx.try_recv() {
                    match cmd {
                        Cmd::Add(path, done) => {
                            if let Entry::Vacant(slot) = watched.entry(path) {
                                next += 1;
                                if let Some(dir) = open(port, next, slot.key().clone()) {
                                    reading.insert(next, dir);
                                    slot.insert(next);
                                }
                            }
                            let _ = done.send(());
                        }
                        Cmd::Remove(path) => {
                            if let Some(&dir) = watched.remove(&path).and_then(|k| reading.get(&k)) {
                                // SAFETY: watched folders are live and open.
                                unsafe { close(dir) };
                            }
                        }
                        Cmd::Stop => {
                            stopping = true;
                            for (_, k) in watched.drain() {
                                if let Some(&dir) = reading.get(&k) {
                                    // SAFETY: as above.
                                    unsafe { close(dir) };
                                }
                            }
                        }
                    }
                }
                continue;
            }
            let Some(&dir) = reading.get(&key) else { continue };
            // SAFETY: the read's completion is here, so the kernel is done with the folder's memory.
            let (path, closed) = unsafe { ((*dir).path.clone(), (*dir).closed) };
            if closed {
                reading.remove(&key);
                // SAFETY: no read under way and no other reference.
                drop(unsafe { Box::from_raw(dir) });
                continue;
            }
            let overflowed = error == ERROR_NOTIFY_ENUM_DIR || (ok && len == 0);
            // A folder that is deleted or moved to the bin ends its read with an error.
            let gone = !ok && !overflowed && !(error == ERROR_ACCESS_DENIED && path.exists());
            // SAFETY: no read is under way until `read` below.
            let changes = unsafe { (*dir).buffer };
            // Read again before handling anything, so as little as possible is missed.
            // SAFETY: the folder is live and open, and nothing is reading it.
            if gone || !unsafe { read(dir) } {
                watched.remove(&path);
                reading.remove(&key);
                // SAFETY: no read under way and no other reference.
                unsafe {
                    CloseHandle((*dir).handle);
                    drop(Box::from_raw(dir));
                }
            }
            if overflowed {
                rescan(&path, &mut handler);
            } else if ok {
                report(&path, &changes, len as usize, &mut handler);
            }
        }
        // SAFETY: nothing is associated with the port any more.
        unsafe { CloseHandle(port) };
    }

    /// More changed than the buffer holds, and Windows says only that. What is in the folder now is looked at instead:
    /// the watcher counts a change like this only for a file just written, and watches any new folder.
    fn rescan(dir: &Path, handler: &mut impl FnMut(Event)) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            handler(Event::new(EventKind::Modify(ModifyKind::Any)).add_path(entry.path()));
        }
    }

    fn report(dir: &Path, changes: &[u32; WORDS], len: usize, handler: &mut impl FnMut(Event)) {
        let bytes = changes.as_ptr().cast::<u8>();
        let len = len.min(size_of_val(changes));
        let header = offset_of!(FILE_NOTIFY_INFORMATION, FileName);
        let mut at = 0;
        while at + header <= len {
            // SAFETY: the record's fixed part lies inside the buffer; read without assuming alignment.
            let (next, action, name) = unsafe {
                let record = bytes.add(at).cast::<FILE_NOTIFY_INFORMATION>();
                (
                    (&raw const (*record).NextEntryOffset).read_unaligned() as usize,
                    (&raw const (*record).Action).read_unaligned(),
                    (&raw const (*record).FileNameLength).read_unaligned() as usize,
                )
            };
            if at + header + name > len {
                return;
            }
            let name: Vec<u16> = (0..name / 2)
                // SAFETY: inside the record's name, checked above to lie inside the buffer.
                .map(|i| unsafe { bytes.add(at + header + i * 2).cast::<u16>().read_unaligned() })
                .collect();
            let kind = match action {
                FILE_ACTION_ADDED => Some(EventKind::Create(CreateKind::Any)),
                FILE_ACTION_REMOVED => Some(EventKind::Remove(RemoveKind::Any)),
                FILE_ACTION_MODIFIED => Some(EventKind::Modify(ModifyKind::Any)),
                FILE_ACTION_RENAMED_OLD_NAME => Some(EventKind::Modify(ModifyKind::Name(RenameMode::From))),
                FILE_ACTION_RENAMED_NEW_NAME => Some(EventKind::Modify(ModifyKind::Name(RenameMode::To))),
                _ => None,
            };
            if let Some(kind) = kind {
                handler(Event::new(kind).add_path(dir.join(OsString::from_wide(&name))));
            }
            if next == 0 {
                return;
            }
            at += next;
        }
    }

    #[cfg(test)]
    mod tests {
        use std::collections::HashSet;
        use std::fs;
        use std::sync::mpsc::Receiver;
        use std::time::Duration;

        use notify::{RecursiveMode, Watcher};

        use super::*;

        fn temp(tag: &str) -> PathBuf {
            let dir = std::env::temp_dir().join(format!("parallax-dirwatch-{tag}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            dir.canonicalize().unwrap()
        }

        fn ours() -> (DirWatcher, Receiver<Event>) {
            let (tx, rx) = mpsc::channel();
            (DirWatcher::new(move |e| drop(tx.send(e))).unwrap(), rx)
        }

        fn drain(rx: &Receiver<Event>) -> Vec<(EventKind, Vec<PathBuf>)> {
            std::iter::from_fn(|| rx.recv_timeout(Duration::from_millis(700)).ok()).map(|e| (e.kind, e.paths)).collect()
        }

        #[test]
        // Windows only, where clearing read-only says nothing about other users.
        #[allow(clippy::permissions_set_readonly_false)]
        fn reports_what_notify_reports() {
            let dir = temp("same");
            let (tx, theirs) = mpsc::channel();
            let mut notify = notify::recommended_watcher(move |e: notify::Result<Event>| drop(tx.send(e.unwrap()))).unwrap();
            notify.watch(&dir, RecursiveMode::NonRecursive).unwrap();
            let (mut watcher, mine) = ours();
            watcher.add(&dir);

            let file = dir.join("é name.txt");
            fs::write(&file, "one").unwrap();
            fs::write(&file, "one two").unwrap();
            let mut read_only = fs::metadata(&file).unwrap().permissions();
            read_only.set_readonly(true);
            fs::set_permissions(&file, read_only.clone()).unwrap();
            read_only.set_readonly(false);
            fs::set_permissions(&file, read_only).unwrap();
            fs::rename(&file, dir.join("b.txt")).unwrap();
            fs::create_dir(dir.join("sub")).unwrap();
            // Not watched: only the folder itself is.
            fs::write(dir.join("sub").join("deep.txt"), "x").unwrap();
            fs::remove_file(dir.join("b.txt")).unwrap();

            let (mine, theirs) = (drain(&mine), drain(&theirs));
            assert!(mine.len() >= 6, "{mine:?}");
            assert_eq!(mine, theirs);
            assert!(mine.iter().all(|(_, paths)| paths[0].parent() == Some(dir.as_path())));
            let _ = fs::remove_dir_all(&dir);
        }

        #[test]
        fn a_burst_that_overflows_the_buffer_loses_no_file() {
            let dir = temp("burst");
            let (tx, rx) = mpsc::channel();
            // Slow to take the first events, so the rest pile up past what the buffer holds.
            let mut slow = true;
            let mut watcher = DirWatcher::new(move |e: Event| {
                if std::mem::take(&mut slow) {
                    thread::sleep(Duration::from_secs(2));
                }
                drop(tx.send(e));
            })
            .unwrap();
            watcher.add(&dir);
            for i in 0..3000 {
                fs::write(dir.join(format!("a-file-with-a-longish-name-{i:05}.txt")), "x").unwrap();
            }
            let seen: HashSet<PathBuf> = drain(&rx).into_iter().flat_map(|(_, paths)| paths).collect();
            assert_eq!(seen.len(), 3000);
            let _ = fs::remove_dir_all(&dir);
        }

        #[test]
        fn a_removed_or_deleted_folder_is_let_go() {
            let base = temp("gone");
            let (a, b) = (base.join("a"), base.join("b"));
            fs::create_dir(&a).unwrap();
            fs::create_dir(&b).unwrap();
            let (mut watcher, rx) = ours();
            watcher.add(&a);
            watcher.add(&a);
            watcher.add(&b);
            watcher.add(&base.join("never-there"));
            watcher.remove(&a);
            thread::sleep(Duration::from_millis(200));
            fs::write(a.join("x"), "x").unwrap();
            assert!(drain(&rx).is_empty());

            fs::remove_dir(&b).unwrap();
            thread::sleep(Duration::from_millis(200));
            // The handle is closed, so the name is free again.
            fs::create_dir(&b).unwrap();
            watcher.add(&b);
            fs::write(b.join("y"), "y").unwrap();
            assert!(drain(&rx).iter().any(|(_, paths)| paths[0] == b.join("y")));
            drop(watcher);
            fs::remove_dir_all(&base).unwrap();
        }
    }
}

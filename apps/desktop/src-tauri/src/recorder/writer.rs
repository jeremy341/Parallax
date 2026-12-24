//! Writes and deletes the recorder's files, one job after another on a thread of its own, so that neither capture nor
//! whoever holds the recorder waits for the disk.
//!
//! The recorder decides first and queues the job while it is held, so jobs are done in the order things happened. A log
//! therefore never names a picture before it is written, and nothing written late brings back what was deleted.

use std::collections::{HashSet, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

use super::footage::{remove_file, sealed_line, Entry, Miss};
use super::lock;
use super::names::children;
use super::seal::Seal;

/// Pictures that may be on their way at once. That rides out a minute of a busy disk and holds a few megabytes. One
/// beyond this is not written, and its time is a gap. Everything else is small and always taken.
pub const QUEUED_PICTURES: usize = 8;

pub enum Job {
    /// A line at the end of a log. The first one creates the log.
    Line {
        log: PathBuf,
        line: Vec<u8>,
        first: bool,
    },
    /// A picture, and then the line that names it
    Picture(Box<Picture>),
    /// Replaces a file in one step. `ends_capture`: what capture produces cannot be kept without it.
    Replace {
        file: PathBuf,
        bytes: Vec<u8>,
        ends_capture: bool,
    },
    /// Deletes files and folders in this order. At the first that stays, those after it stay too.
    Delete(Vec<PathBuf>),
    /// Deletes what is in the folder of a run and not in `known`.
    Sweep {
        dir: PathBuf,
        known: HashSet<String>,
    },
}

pub struct Picture {
    pub file: PathBuf,
    pub sealed: Vec<u8>,
    pub log: PathBuf,
    pub line: Vec<u8>,
    pub run: String,
    pub n: u32,
    /// What takes the place of `line` if the picture cannot be written, so that the log never names it
    pub t: u64,
    pub context: String,
    pub seal: Seal,
}

/// What the recorder has to hear of. Either way capture ends.
#[derive(Debug)]
pub enum Failure {
    /// This picture is not on the disk.
    Picture {
        run: String,
        n: u32,
    },
    Other,
}

#[derive(Default)]
struct State {
    jobs: VecDeque<Job>,
    pushed: u64,
    done: u64,
    pictures: usize,
    /// Run and number of the pictures that are not known to be on the disk: queued, being written, or failed and not
    /// yet heard of
    unwritten: Vec<(String, u32)>,
    /// Numbers of the jobs that failed, the latest ones
    failed: VecDeque<u64>,
    news: Vec<Failure>,
    /// Replacing and deleting that failed, to be tried again, with the bytes that are still there
    stuck: Vec<(Job, u64)>,
    /// Logs a line could not be added to. Nothing added later could be read.
    broken: Vec<PathBuf>,
    /// Written, but maybe not on the disk yet
    unsynced: Vec<File>,
    closed: bool,
}

impl State {
    fn queue(&mut self, job: Job) {
        if let Job::Picture(picture) = &job {
            self.pictures += 1;
            self.unwritten.push((picture.run.clone(), picture.n));
        }
        self.pushed += 1;
        self.jobs.push_back(job);
    }
}

#[derive(Default)]
pub struct Disk {
    state: Mutex<State>,
    changed: Condvar,
    /// Held by whoever does the next job, so that they are done in order.
    working: Mutex<()>,
    /// Held while files are forced to the disk.
    syncing: Mutex<()>,
}

impl Disk {
    pub fn push(&self, job: Job) {
        let mut state = lock(&self.state);
        // What failed before must not undo this later.
        state.stuck.retain(|(old, _)| !job.replaces(old));
        state.queue(job);
        self.changed.notify_all();
    }

    pub fn has_room_for_a_picture(&self) -> bool {
        lock(&self.state).pictures < QUEUED_PICTURES
    }

    /// The first picture of a run that may not be on the disk. What was queued after it is not there either.
    pub fn first_unwritten(&self, run: &str) -> Option<u32> {
        let state = lock(&self.state);
        let of_run = state.unwritten.iter().filter(|(id, _)| id == run);
        of_run.map(|(_, n)| *n).min()
    }

    /// Bytes of files that were to be deleted and are still there
    pub fn stuck_bytes(&self) -> u64 {
        lock(&self.state).stuck.iter().map(|(_, bytes)| bytes).sum()
    }

    /// The number of the last job that was queued.
    pub fn mark(&self) -> u64 {
        lock(&self.state).pushed
    }

    /// Waits until the jobs after `from` up to `to` are done. False if one of them failed.
    pub fn wait(&self, from: u64, to: u64) -> bool {
        let state = lock(&self.state);
        let state = self.changed.wait_while(state, |state| state.done < to);
        let state = state.unwrap_or_else(std::sync::PoisonError::into_inner);
        !state.failed.iter().any(|&job| job > from && job <= to)
    }

    /// Like `wait`, but gives up after `within`, for who only wants to tell the latest if the disk is quick.
    pub fn catch_up(&self, within: Duration) {
        let to = self.mark();
        let state = lock(&self.state);
        let behind = |state: &mut State| state.done < to;
        drop(self.changed.wait_timeout_while(state, within, behind));
    }

    /// What could not be written. The caller takes those pictures back before it lets go of the recorder.
    pub fn take_news(&self) -> Vec<Failure> {
        let mut state = lock(&self.state);
        let news = mem::take(&mut state.news);
        for failure in &news {
            if let Failure::Picture { run, n } = failure {
                state.unwritten.retain(|(id, k)| (id, k) != (run, n));
            }
        }
        news
    }

    /// Something is still to be written, deleted, forced to the disk or told.
    pub fn is_busy(&self) -> bool {
        let state = lock(&self.state);
        state.done < state.pushed
            || !state.unsynced.is_empty()
            || !state.stuck.is_empty()
            || !state.news.is_empty()
    }

    /// Queues again what failed, in one step, so that nothing queued meanwhile comes to stand before it.
    pub fn retry(&self) {
        let mut state = lock(&self.state);
        for (job, _) in mem::take(&mut state.stuck) {
            state.queue(job);
        }
        self.changed.notify_all();
    }

    /// Forces what was written to the disk. That can take seconds. False if the disk refuses.
    pub fn sync(&self) -> bool {
        // One at a time, so that the app does not end while files are still on their way.
        let _syncing = lock(&self.syncing);
        let files = mem::take(&mut lock(&self.state).unsynced);
        // Every file, also after one that fails.
        let failed = files.iter().filter(|file| file.sync_data().is_err());
        failed.count() == 0
    }

    /// Closes what was written without forcing it to the disk, which tests would spend most of their time on.
    #[cfg(test)]
    pub fn let_go(&self) {
        lock(&self.state).unsynced.clear();
    }

    /// Lets the queue finish and forces it to the disk, but waits no longer than `within`. False if that was not enough.
    pub fn finish(self: &Arc<Self>, within: Duration) -> bool {
        let (disk, (done, wait)) = (self.clone(), mpsc::channel());
        let to = self.mark();
        let finishing = thread::Builder::new().spawn(move || {
            disk.wait(to, to);
            disk.sync();
            let _ = done.send(());
        });
        finishing.is_ok() && wait.recv_timeout(within).is_ok()
    }

    /// What the writer thread does until `close`.
    pub fn serve(&self) {
        loop {
            let state = lock(&self.state);
            let idle = |state: &mut State| state.jobs.is_empty() && !state.closed;
            let state = self.changed.wait_while(state, idle);
            let state = state.unwrap_or_else(std::sync::PoisonError::into_inner);
            if state.jobs.is_empty() {
                return;
            }
            drop(state);
            self.run_next();
        }
    }

    #[cfg(test)]
    pub fn close(&self) {
        lock(&self.state).closed = true;
        self.changed.notify_all();
    }

    /// Keeps the writer from doing anything while what this returns is held, like a disk that answers nothing.
    #[cfg(test)]
    pub fn stall(&self) -> std::sync::MutexGuard<'_, ()> {
        lock(&self.working)
    }

    /// Does what is queued on this thread.
    pub fn run_pending(&self) {
        while self.run_next() {}
    }

    fn run_next(&self) -> bool {
        let _working = lock(&self.working);
        let mut state = lock(&self.state);
        let Some(job) = state.jobs.pop_front() else {
            return false;
        };
        let broken = state.broken.clone();
        drop(state);

        let picture = match &job {
            Job::Picture(picture) => Some((picture.run.clone(), picture.n)),
            _ => None,
        };
        let done = job.run(&broken);

        let mut state = lock(&self.state);
        state.done += 1;
        if let Some(picture) = picture {
            state.pictures -= 1;
            // One that failed stays on the list until the recorder has heard of it.
            if !done.failed {
                state.unwritten.retain(|known| *known != picture);
            }
        }
        state.unsynced.extend(done.written);
        state.broken.extend(done.broke);
        if done.failed {
            let number = state.done;
            state.failed.push_back(number);
            if state.failed.len() > 100 {
                state.failed.pop_front();
            }
        }
        state.news.extend(done.news);
        if let Some((again, bytes)) = done.again {
            // Unless something queued since takes its place.
            if !state.jobs.iter().any(|later| later.replaces(&again)) {
                state.stuck.push((again, bytes));
            }
        }
        self.changed.notify_all();
        true
    }
}

/// How one job went
#[derive(Default)]
struct Done {
    failed: bool,
    news: Option<Failure>,
    again: Option<(Job, u64)>,
    broke: Option<PathBuf>,
    written: Vec<File>,
}

impl Job {
    fn paths(&self) -> Vec<&Path> {
        match self {
            Job::Line { log, .. } => vec![log],
            Job::Picture(picture) => vec![&picture.file, &picture.log],
            Job::Replace { file, .. } => vec![file],
            Job::Delete(paths) => paths.iter().map(PathBuf::as_path).collect(),
            Job::Sweep { .. } => Vec::new(),
        }
    }

    /// Doing `older` after this one would undo it.
    fn replaces(&self, older: &Job) -> bool {
        let deletes = matches!(self, Job::Delete(_));
        let older = older.paths();
        self.paths().iter().any(|new| {
            // Writing into a folder also counts.
            let touches = |old: &&Path| new == old || (!deletes && new.starts_with(old));
            older.iter().any(touches)
        })
    }

    fn run(self, broken: &[PathBuf]) -> Done {
        let mut done = Done::default();
        match self {
            Job::Line { log, line, first } => match append(&log, &line, first, broken) {
                Ok(file) => done.written.push(file),
                Err(_) => {
                    done.failed = true;
                    done.news = Some(Failure::Other);
                    done.broke = Some(log);
                }
            },
            Job::Picture(picture) => return picture.write(broken),
            Job::Replace {
                file,
                bytes,
                ends_capture,
            } => {
                if replace(&file, &bytes).is_err() {
                    done.failed = true;
                    done.news = ends_capture.then_some(Failure::Other);
                    let again = Job::Replace {
                        file,
                        bytes,
                        ends_capture,
                    };
                    done.again = Some((again, 0));
                }
            }
            Job::Delete(mut paths) => {
                let stays = paths.iter().position(|path| remove(path).is_err());
                if let Some(i) = stays {
                    let rest = paths.split_off(i);
                    let size = |path: &PathBuf| fs::metadata(path).ok().filter(|m| m.is_file());
                    let bytes = rest.iter().filter_map(size).map(|m| m.len()).sum();
                    done.failed = true;
                    done.again = Some((Job::Delete(rest), bytes));
                }
            }
            Job::Sweep { dir, known } => {
                for (name, path) in children(&dir) {
                    if !known.contains(&name) {
                        let _ = fs::remove_file(path);
                    }
                }
            }
        }
        done
    }
}

impl Picture {
    fn write(self, broken: &[PathBuf]) -> Done {
        let mut done = Done::default();
        let write = || -> io::Result<File> {
            if broken.contains(&self.log) {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            let mut file = File::create(&self.file)?;
            file.write_all(&self.sealed)?;
            Ok(file)
        };
        match write() {
            Ok(file) => match append(&self.log, &self.line, false, broken) {
                Ok(log) => {
                    done.written = vec![file, log];
                    return done;
                }
                Err(_) => done.broke = Some(self.log.clone()),
            },
            Err(_) => {
                let lost = Entry::Miss {
                    t: self.t,
                    reason: Miss::Lost,
                };
                let instead = sealed_line(&lost, &self.context, self.seal)
                    .and_then(|line| append(&self.log, &line, false, broken));
                match instead {
                    Ok(log) => done.written.push(log),
                    Err(_) => done.broke = Some(self.log.clone()),
                }
            }
        }
        // No log names it, or it is cut short.
        let _ = remove_file(&self.file);
        done.failed = true;
        done.news = Some(Failure::Picture {
            run: self.run,
            n: self.n,
        });
        done
    }
}

fn append(log: &Path, line: &[u8], first: bool, broken: &[PathBuf]) -> io::Result<File> {
    if broken.iter().any(|known| known == log) {
        return Err(io::ErrorKind::BrokenPipe.into());
    }
    let mut options = OpenOptions::new();
    options.append(true);
    if first {
        if let Some(folder) = log.parent() {
            fs::create_dir_all(folder)?;
        }
        options.create_new(true);
    }
    let mut file = options.open(log)?;
    file.write_all(line)?;
    Ok(file)
}

/// Replaces the file in one step, so that a crash leaves the old one or the new one.
fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = path.with_extension("tmp");
    let written = File::create(&new).and_then(|mut file| {
        file.write_all(bytes)?;
        file.sync_data()?;
        drop(file);
        fs::rename(&new, path)
    });
    if written.is_err() {
        let _ = fs::remove_file(&new);
    }
    written
}

/// Fine if it is already gone.
fn remove(path: &Path) -> io::Result<()> {
    if !path.is_dir() {
        return remove_file(path);
    }
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

//! Footage on the disk: what was captured from one switching on to one switching off, in segments of a minute.
//!
//! A run is one folder. Each segment has a log of what happened in it, and each picture is a file of its own. All of
//! it is sealed. The logs are the only source for what was captured and what was not. Times are milliseconds since the
//! run began, on a clock that keeps counting while the computer sleeps. Each log says how they map to the time of day.
//! Nothing here reads the screen or knows about Tauri.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use serde::{Deserialize, Serialize};

use super::names::children;
use super::seal::Seal;

/// The frame rate, and the only place it is set: the time between two pictures. Six pictures a minute is what the plan
/// calls the standard profile, and the cadence Lookout and Lapse use. The app, the pages and the gaps follow it.
pub const FRAME_INTERVAL_MS: u64 = 10_000;
/// One picture a second, the most the plan allows for.
pub const FASTEST_INTERVAL_MS: u64 = 1_000;
const _: () = assert!(FRAME_INTERVAL_MS >= FASTEST_INTERVAL_MS);
/// Two pictures further apart than this do not vouch for the time between them.
pub const LATE_MS: u64 = FRAME_INTERVAL_MS * 3 / 2;
/// Segments are deleted whole, so this is how exactly the buffer keeps to its length.
pub const SEGMENT_MS: u64 = 60_000;
/// Every log entry is decrypted on its own, which takes most of the time of reading footage back, so a few threads
/// share the segments. More than this gains little and takes from what else starts with the computer.
const READERS: usize = 4;
/// How many of the newest pictures of a run are looked into when it is read back. A picture is forced to the disk after
/// its log line is written, so a power cut can leave one that has its full length and nothing in it.
const CHECKED: usize = 30;

/// `total_ms` counts while the computer sleeps, `awake_ms` does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    pub total_ms: u64,
    pub awake_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceKind {
    Screen,
    Window,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Surface {
    pub kind: SurfaceKind,
    pub name: String,
    pub app: Option<String>,
}

/// Why there is no picture for a moment when there should have been one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Miss {
    Asleep,
    /// The app did not get to run, or the picture did not come, in time.
    Stalled,
    /// Locked, or showing a prompt that Windows keeps to itself.
    Locked,
    /// Minimized, hidden or on another virtual desktop.
    Hidden,
    /// The window asks Windows not to let it be captured.
    Blocked,
    NotResponding,
    ScreenMissing,
    /// Every pixel had the same colour.
    Blank,
    Failed,
    /// An app the user excluded, or a private browser window, was open there.
    Private,
    /// The picture was taken, but its file is gone or cut short.
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    User,
    WindowClosed,
    StorageFull,
    WriteFailed,
    AppQuit,
    /// The log has no end: the app or the computer stopped without warning.
    Interrupted,
    /// The log cannot be read.
    Damaged,
}

/// Which computer, start of the app and surface the footage is from. All of them are random or salted with something
/// random that never leaves this computer (`identity.rs`), so they name nobody and nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    pub device_id: String,
    /// New at every start of the app, and so at every start of the computer. `mono_ms` values only compare under the
    /// same one.
    pub boot_id: String,
    pub surface_id: String,
    /// What the running clock read when the run began: milliseconds since the computer started, sleep included.
    pub mono_ms: u64,
    /// The time between two pictures that was asked for
    pub interval_ms: u64,
}

/// How the running clock maps to the time of day. It gets the next number when someone or something sets the clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClockMap {
    pub revision: u32,
    /// Unix milliseconds at the time of the entry that holds this
    pub wall_ms: i64,
}

/// Why a picture was taken at that moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    Interval,
    Start,
    Resume,
    /// The first of a session of project work
    Session,
    /// Another window came to the front, or what was captured became visible again.
    Context,
    /// The user saved the last minutes.
    Save,
    /// The last one before the user turned capture off, or stopped keeping everything
    End,
}

/// What is known about one picture besides its size. Footage from before version 2 has none of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shot {
    /// What the clock of the computer said, in Unix milliseconds. The time of the entry is the one to count with.
    pub wall_ms: i64,
    /// The pixels were read between the time of the entry and this long after it.
    pub took_ms: u32,
    pub why: Why,
    /// `sha256:` and the hash of the picture file before it was sealed
    pub digest: String,
    /// How much of a captured window was visible on the screen, in percent. Nothing for a whole screen.
    pub visible: Option<u8>,
    /// Some window on the screen refuses to be captured, so its place is black or shows what is behind it.
    pub withheld: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Entry {
    /// First in every segment, so that each one can be read without the others.
    Open {
        t: u64,
        version: u32,
        /// When the run began, in Unix milliseconds
        started_at: i64,
        surface: Surface,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        origin: Option<Origin>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        clock: Option<ClockMap>,
    },
    Frame {
        t: u64,
        n: u32,
        width: u32,
        height: u32,
        /// Size of the sealed file
        bytes: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shot: Option<Shot>,
    },
    /// Holds until the next entry.
    Miss {
        t: u64,
        reason: Miss,
    },
    Pause {
        t: u64,
    },
    Resume {
        t: u64,
    },
    Stop {
        t: u64,
        reason: End,
    },
}

impl Entry {
    pub fn t(&self) -> u64 {
        match self {
            Entry::Open { t, .. }
            | Entry::Frame { t, .. }
            | Entry::Miss { t, .. }
            | Entry::Pause { t }
            | Entry::Resume { t }
            | Entry::Stop { t, .. } => *t,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cover {
    /// Between two pictures taken on time.
    Captured,
    Paused,
    /// Before the first picture, or between the last one and a pause or stop.
    Edge,
    /// Captured at the time, but deleted since.
    Dropped,
    #[serde(untagged)]
    Missing(Miss),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Stretch {
    pub from_ms: u64,
    pub to_ms: u64,
    pub cover: Cover,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub seq: u32,
    /// Empty when the log cannot be read.
    pub entries: Vec<Entry>,
    /// The log and its pictures
    pub bytes: u64,
}

impl Segment {
    pub fn start(&self) -> u64 {
        self.entries.first().map_or(0, Entry::t)
    }

    pub fn end(&self) -> u64 {
        self.entries.last().map_or(0, Entry::t)
    }

    pub fn readable(&self) -> bool {
        !self.entries.is_empty()
    }

    /// The time of day at `t`, in Unix milliseconds, by the clock this segment was written under.
    pub fn wall(&self, t: u64) -> Option<i64> {
        match self.entries.first()? {
            Entry::Open {
                t: open,
                clock: Some(clock),
                ..
            } => Some(clock.wall_ms + t as i64 - *open as i64),
            Entry::Open { started_at, .. } => Some(started_at + t as i64),
            _ => None,
        }
    }

    pub fn clock(&self) -> Option<ClockMap> {
        match self.entries.first()? {
            Entry::Open { clock, .. } => *clock,
            _ => None,
        }
    }

    /// (number, time) of each picture
    pub fn frames(&self) -> impl Iterator<Item = (u32, u64)> + '_ {
        self.entries.iter().filter_map(|entry| match entry {
            Entry::Frame { t, n, .. } => Some((*n, *t)),
            _ => None,
        })
    }
}

/// What each stretch of these segments of one run holds, from their logs alone. `segments` are in order.
pub fn coverage<'a>(segments: impl IntoIterator<Item = &'a Segment>) -> Vec<Stretch> {
    let mut out: Vec<Stretch> = Vec::new();
    let mut before: Option<(u32, &Entry)> = None;
    for segment in segments {
        for entry in &segment.entries {
            let Some((seq, last)) = before else {
                before = Some((segment.seq, entry));
                continue;
            };
            let dropped = segment.seq > seq + 1;
            // It opens where the segment before it left off, unless that one is gone.
            if matches!(entry, Entry::Open { .. }) && !dropped {
                before = Some((segment.seq, last));
                continue;
            }
            before = Some((segment.seq, entry));
            let (from_ms, to_ms) = (last.t(), entry.t());
            if to_ms <= from_ms {
                continue;
            }
            let cover = match (last, entry) {
                _ if dropped => Cover::Dropped,
                (Entry::Pause { .. }, _) => Cover::Paused,
                (Entry::Miss { reason, .. }, _) | (_, Entry::Miss { reason, .. }) => {
                    Cover::Missing(*reason)
                }
                _ if to_ms - from_ms > LATE_MS => Cover::Missing(Miss::Stalled),
                (Entry::Frame { .. }, Entry::Frame { .. }) => Cover::Captured,
                _ => Cover::Edge,
            };
            match out.last_mut() {
                Some(last) if last.cover == cover && last.to_ms == from_ms => last.to_ms = to_ms,
                _ => out.push(Stretch {
                    from_ms,
                    to_ms,
                    cover,
                }),
            }
        }
    }
    out
}

pub fn captured_ms(stretches: &[Stretch]) -> u64 {
    stretches
        .iter()
        .filter(|s| s.cover == Cover::Captured)
        .map(|s| s.to_ms - s.from_ms)
        .sum()
}

pub struct Run {
    pub id: String,
    pub dir: PathBuf,
    pub started_at: i64,
    pub surface: Surface,
    /// When the run began on this computer's running clock. Before zero if that was before the computer started.
    pub origin_ms: i64,
    /// Nothing for footage from before version 2
    pub origin: Option<Origin>,
    /// The mapping new segments are written under, as its number and the time of day at the start of the run
    pub clock: Option<(u32, i64)>,
    pub next_seq: u32,
    pub segments: Vec<Segment>,
}

impl Run {
    pub fn at(&self, now: Clock) -> u64 {
        (now.total_ms as i64 - self.origin_ms).max(0) as u64
    }

    pub fn log_path(&self, seq: u32) -> PathBuf {
        self.dir.join(log_name(seq))
    }

    pub fn picture(&self, n: u32) -> (PathBuf, String) {
        (
            self.dir.join(picture_name(n)),
            format!("{}/{n}.pic", self.id),
        )
    }

    /// Starts a new segment. Returns the first line of its log, which the writer creates with it.
    pub fn open(&mut self, t: u64, seal: Seal) -> io::Result<Line> {
        let entry = Entry::Open {
            t,
            version: 2,
            started_at: self.started_at,
            surface: self.surface.clone(),
            origin: self.origin.clone(),
            clock: self.clock.map(|(revision, zero)| ClockMap {
                revision,
                wall_ms: zero + t as i64,
            }),
        };
        self.segments.push(Segment {
            seq: self.next_seq,
            entries: Vec::new(),
            bytes: 0,
        });
        match self.append(entry, seal) {
            Ok(line) => {
                self.next_seq += 1;
                Ok(line)
            }
            Err(error) => {
                self.segments.pop();
                Err(error)
            }
        }
    }

    /// Adds an entry to the newest segment. Returns the line of its log, which the caller has written.
    pub fn append(&mut self, entry: Entry, seal: Seal) -> io::Result<Line> {
        let Some(segment) = self.segments.last_mut() else {
            return Err(io::ErrorKind::NotFound.into());
        };
        let context = entry_context(&self.id, segment.seq, segment.entries.len());
        let bytes = sealed_line(&entry, &context, seal)?;
        let picture = match entry {
            Entry::Frame { bytes, .. } => bytes,
            _ => 0,
        };
        segment.bytes += bytes.len() as u64 + picture;
        segment.entries.push(entry);
        Ok(Line { bytes, context })
    }

    /// Takes a segment out. Returns it with its files, the log first: a log without its pictures would claim what is
    /// not there.
    pub fn take(&mut self, seq: u32) -> Option<(Segment, Vec<PathBuf>)> {
        let i = self.segments.iter().position(|s| s.seq == seq)?;
        let segment = self.segments.remove(i);
        let pictures = segment.frames().map(|(n, _)| self.picture(n).0);
        let files = [self.log_path(seq)].into_iter().chain(pictures).collect();
        Some((segment, files))
    }

    /// Takes back pictures that are not on the disk, or are about to be deleted. Returns the bytes this freed.
    pub fn lose(&mut self, pictures: &[u32]) -> u64 {
        let mut freed = 0;
        for segment in &mut self.segments {
            for entry in &mut segment.entries {
                let Entry::Frame { t, n, bytes, .. } = *entry else {
                    continue;
                };
                if pictures.contains(&n) {
                    let reason = Miss::Lost;
                    *entry = Entry::Miss { t, reason };
                    segment.bytes = segment.bytes.saturating_sub(bytes);
                    freed += bytes;
                }
            }
        }
        freed
    }

    /// Removes files that no log speaks of, unless they may belong to a log that cannot be read.
    pub fn sweep(&self) {
        if self.segments.iter().all(Segment::readable) {
            for (path, _) in self.unknown_files() {
                let _ = fs::remove_file(path);
            }
        }
    }

    /// Files that no log speaks of may belong to one that cannot be read. They take up space all the same.
    pub fn count_unreadable(&mut self) {
        let bytes: u64 = self.unknown_files().iter().map(|(_, bytes)| bytes).sum();
        let last = self.segments.iter_mut().rfind(|s| !s.readable());
        if let Some(segment) = last {
            segment.bytes += bytes;
        }
    }

    /// The names of the files that the logs speak of
    pub fn known_files(&self) -> HashSet<String> {
        self.segments
            .iter()
            .flat_map(|s| {
                let pictures = s.frames().map(|(n, _)| picture_name(n));
                pictures.chain([log_name(s.seq)])
            })
            .collect()
    }

    /// Path and size of the files that no log speaks of
    fn unknown_files(&self) -> Vec<(PathBuf, u64)> {
        let known = self.known_files();
        children(&self.dir)
            .into_iter()
            .filter(|(name, _)| !known.contains(name))
            .map(|(_, path)| {
                let bytes = fs::metadata(&path).map_or(0, |file| file.len());
                (path, bytes)
            })
            .collect()
    }

    /// A run of which nothing is known yet, with the numbers of its logs.
    fn found(dir: PathBuf, id: String, now: Clock, wall_ms: i64) -> (Run, Vec<u32>, Sizes) {
        let mut seqs = Vec::new();
        let mut sizes = Sizes::new();
        // The listing has the size of every file, which spares asking for each picture on its own.
        for file in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = file.file_name();
            let log = name.to_str().and_then(|name| name.strip_suffix(".log"));
            if let Some(seq) = log.and_then(|seq| seq.parse().ok()) {
                seqs.push(seq);
            }
            if let Ok(known) = file.metadata() {
                sizes.insert(name, known.len());
            }
        }
        seqs.sort_unstable();
        let run = Run {
            id,
            dir,
            started_at: wall_ms,
            surface: Surface::unknown(),
            origin_ms: now.total_ms as i64,
            origin: None,
            clock: None,
            next_seq: seqs.last().map_or(1, |last| last + 1),
            segments: Vec::new(),
        };
        (run, seqs, sizes)
    }

    /// Takes a segment that was read, in order of its number.
    fn add(&mut self, segment: Segment, now: Clock, wall_ms: i64) {
        if let Some(Entry::Open {
            started_at,
            surface,
            origin,
            ..
        }) = segment.entries.first()
        {
            self.started_at = *started_at;
            self.surface = surface.clone();
            self.origin.clone_from(origin);
            // By the last mapping, because the clock may have been set while the run went on.
            let began = segment.wall(0).unwrap_or(*started_at);
            self.clock = segment.clock().map(|clock| (clock.revision, began));
            self.origin_ms = now.total_ms as i64 - (wall_ms - began);
        }
        self.segments.push(segment);
    }

    /// Takes back the newest pictures whose content never reached the disk, so that nothing claims to show them.
    fn check_newest(&mut self) {
        let mut left = CHECKED;
        for i in (0..self.segments.len()).rev() {
            for k in (0..self.segments[i].entries.len()).rev() {
                let Entry::Frame { t, n, bytes, .. } = self.segments[i].entries[k] else {
                    continue;
                };
                if left == 0 {
                    return;
                }
                left -= 1;
                if ends_in_zeros(&self.picture(n).0) {
                    let segment = &mut self.segments[i];
                    segment.bytes -= bytes;
                    segment.entries[k] = Entry::Miss {
                        t,
                        reason: Miss::Lost,
                    };
                }
            }
        }
    }

    /// Reads one log. A crash can cut its last entry short, which ends it there.
    pub fn read(&self, seq: u32, seal: Seal) -> Segment {
        self.read_listed(seq, seal, &Sizes::new())
    }

    fn read_listed(&self, seq: u32, seal: Seal, sizes: &Sizes) -> Segment {
        let log = fs::read(self.log_path(seq)).unwrap_or_default();
        let mut entries = Vec::new();
        let mut bytes = log.len() as u64;
        let mut rest = log.as_slice();
        while let Some((sealed, after)) = split_entry(rest) {
            let context = entry_context(&self.id, seq, entries.len());
            let Some(entry) = (seal.open)(sealed, &context)
                .ok()
                .and_then(|json| serde_json::from_slice::<Entry>(&json).ok())
            else {
                break;
            };
            if entries.is_empty() != matches!(entry, Entry::Open { .. }) {
                break;
            }
            rest = after;
            entries.push(match entry {
                Entry::Frame {
                    t, n, bytes: size, ..
                } => {
                    // The listing can lag behind after a power cut, so the file itself has the last word.
                    let listed = sizes.get(&OsString::from(picture_name(n)));
                    let is_whole = listed == Some(&size)
                        || fs::metadata(self.picture(n).0).map_or(0, |file| file.len()) == size;
                    if is_whole {
                        bytes += size;
                        entry
                    } else {
                        Entry::Miss {
                            t,
                            reason: Miss::Lost,
                        }
                    }
                }
                entry => entry,
            });
        }
        Segment {
            seq,
            entries,
            bytes,
        }
    }
}

/// One entry of a log as it is written
pub struct Line {
    /// Its length and the sealed entry
    pub bytes: Vec<u8>,
    /// What it was sealed as, which says where in which log it belongs
    pub context: String,
}

pub fn sealed_line(entry: &Entry, context: &str, seal: Seal) -> io::Result<Vec<u8>> {
    let sealed = (seal.close)(&serde_json::to_vec(entry)?, context)?;
    let mut line = (sealed.len() as u32).to_le_bytes().to_vec();
    line.extend(sealed);
    Ok(line)
}

/// The size of every file in the folder of a run, by its name.
type Sizes = HashMap<OsString, u64>;

fn log_name(seq: u32) -> String {
    format!("{seq:06}.log")
}

fn picture_name(n: u32) -> String {
    format!("{n:06}.pic")
}

/// Reads runs back as far as their logs can be read. Each is given as its id and folder.
pub fn load_runs(
    folders: Vec<(String, PathBuf)>,
    seal: Seal,
    now: Clock,
    wall_ms: i64,
) -> Vec<Run> {
    let mut found: Vec<(Run, Vec<u32>, Sizes)> = folders
        .into_iter()
        .map(|(id, dir)| Run::found(dir, id, now, wall_ms))
        .collect();
    let logs: Vec<(usize, u32)> = found
        .iter()
        .enumerate()
        .flat_map(|(i, (_, seqs, _))| seqs.iter().map(move |seq| (i, *seq)))
        .collect();
    let next = AtomicUsize::new(0);
    let read = || {
        let mut read = Vec::new();
        while let Some(&(i, seq)) = logs.get(next.fetch_add(1, Ordering::Relaxed)) {
            let (run, _, sizes) = &found[i];
            read.push((i, run.read_listed(seq, seal, sizes)));
        }
        read
    };
    let threads = thread::available_parallelism().map_or(1, |n| n.get().min(READERS));
    let mut segments: Vec<(usize, Segment)> = thread::scope(|scope| {
        let others: Vec<_> = (1..threads)
            .filter_map(|_| thread::Builder::new().spawn_scoped(scope, read).ok())
            .collect();
        let mut all = read();
        for other in others {
            all.extend(
                other
                    .join()
                    .unwrap_or_else(|p| std::panic::resume_unwind(p)),
            );
        }
        all
    });
    segments.sort_unstable_by_key(|(i, segment)| (*i, segment.seq));
    for (i, segment) in segments {
        found[i].0.add(segment, now, wall_ms);
    }
    found
        .into_iter()
        .map(|(mut run, _, _)| {
            run.check_newest();
            run.sweep();
            run.count_unreadable();
            run
        })
        .collect()
}

/// Data that was never written reads as zeros up to the end of the file, and sealed data does not end like that. A
/// file that cannot be looked into right now is left alone.
fn ends_in_zeros(path: &Path) -> bool {
    let tail = File::open(path).and_then(|mut file| {
        let mut tail = vec![0; file.metadata()?.len().min(32) as usize];
        file.seek(SeekFrom::End(-(tail.len() as i64)))?;
        file.read_exact(&mut tail)?;
        Ok(tail)
    });
    tail.is_ok_and(|tail| tail.iter().all(|byte| *byte == 0))
}

fn entry_context(run: &str, seq: u32, i: usize) -> String {
    format!("{run}/{seq}.log/{i}")
}

fn split_entry(log: &[u8]) -> Option<(&[u8], &[u8])> {
    let (length, rest) = log.split_first_chunk::<4>()?;
    let length = u32::from_le_bytes(*length) as usize;
    (rest.len() >= length).then(|| rest.split_at(length))
}

/// Fine if it is already gone.
pub fn remove_file(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

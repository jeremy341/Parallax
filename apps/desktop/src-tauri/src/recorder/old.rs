//! Recordings from before there was a buffer: a folder each beside the footage, with plain JPEG files and one log.
//! They become kept recordings, sealed like everything else, and the plain files go.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use serde::Deserialize;

use super::footage::{Clock, End, Entry, Miss, Run, Surface, SurfaceKind, SEGMENT_MS};
use super::kept::KeptKind;
use super::names::{children, new_name, valid_id};
use super::replay::{Recorder, FOOTAGE};

#[derive(Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
enum Line {
    Start {
        started_at: i64,
        surface: Surface,
    },
    Frame {
        t: u64,
        n: u32,
        width: u32,
        height: u32,
    },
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

impl Recorder {
    /// A recording is only deleted once all of it is on the disk in its new place. If that fails it stays as it was,
    /// and the next start of the app tries again.
    pub(super) fn take_over_old(&mut self, now: Clock, wall_ms: i64) {
        for (id, dir) in children(&self.root) {
            if !valid_id(&id) || !dir.is_dir() {
                continue;
            }
            let from = self.disk.mark();
            let Ok(kept) = self.take_over(&dir, now, wall_ms) else {
                continue;
            };
            // The old one may only go once the new one is complete.
            self.disk.run_pending();
            if self.disk.wait(from, self.disk.mark()) {
                let _ = fs::remove_dir_all(dir);
            } else {
                let _ = self.delete(&kept);
            }
        }
        self.runs.sort_by_key(|run| run.origin_ms);
    }

    /// Returns the id of the kept recording it became.
    fn take_over(&mut self, old: &Path, now: Clock, wall_ms: i64) -> io::Result<String> {
        let log = fs::read(old.join("log.jsonl")).unwrap_or_default();
        let log = String::from_utf8_lossy(&log);
        // A line cut short by a crash ends it.
        let mut lines = log
            .lines()
            .map_while(|line| serde_json::from_str::<Line>(line).ok());
        let (started_at, surface, readable) = match lines.next() {
            Some(Line::Start {
                started_at,
                surface,
            }) => (started_at, surface, true),
            _ => (wall_ms, Surface::unknown(), false),
        };
        let folder = self.root.join(FOOTAGE);
        let (id, dir) = new_name(&folder, started_at, "", |path| fs::create_dir(path))?;
        let mut run = Run {
            id: id.clone(),
            dir,
            started_at,
            surface,
            origin_ms: now.total_ms as i64 - (wall_ms - started_at),
            origin: None,
            clock: None,
            next_seq: 1,
            segments: Vec::new(),
        };
        let ended = if readable {
            self.copy(old, &mut run, lines)
        } else {
            self.copy_unreadable(old, &mut run).map(|()| true)
        };
        let kept = ended.and_then(|ended| {
            let segments = (1, run.next_seq - 1);
            // Left open, it says that it was cut off.
            let until = (!ended).then_some(0);
            self.add_kept(KeptKind::Manual, id, segments, until, None, wall_ms)
        });
        if kept.is_err() {
            let _ = fs::remove_dir_all(&run.dir);
        } else {
            self.runs.push(run);
        }
        kept
    }

    /// True if the recording has an end.
    fn copy(
        &self,
        old: &Path,
        run: &mut Run,
        lines: impl Iterator<Item = Line>,
    ) -> io::Result<bool> {
        let mut ended = false;
        let mut log = self.open_now(run, 0)?;
        for line in lines {
            let entry = match line {
                Line::Start { .. } => break,
                Line::Miss { t, reason } => Entry::Miss { t, reason },
                Line::Pause { t } => Entry::Pause { t },
                Line::Resume { t } => Entry::Resume { t },
                Line::Stop { t, reason } => Entry::Stop { t, reason },
                Line::Frame {
                    t,
                    n,
                    width,
                    height,
                } => match self.copy_picture(old, run, n)? {
                    Some(bytes) => Entry::Frame {
                        t,
                        n,
                        width,
                        height,
                        bytes,
                        shot: None,
                    },
                    None => Entry::Miss {
                        t,
                        reason: Miss::Lost,
                    },
                },
            };
            ended = matches!(entry, Entry::Stop { .. });
            let start = run.segments.last().map_or(0, |segment| segment.start());
            if entry.t() >= start + SEGMENT_MS {
                log.sync_data()?;
                log = self.open_now(run, entry.t())?;
            }
            log.write_all(&run.append(entry, self.seal)?.bytes)?;
        }
        log.sync_data()?;
        Ok(ended)
    }

    /// Creates the log of a new segment here and now. Capture cannot be on yet, so nobody waits for this.
    fn open_now(&self, run: &mut Run, t: u64) -> io::Result<File> {
        let mut log = File::create_new(run.log_path(run.next_seq))?;
        log.write_all(&run.open(t, self.seal)?.bytes)?;
        Ok(log)
    }

    /// Without its log a recording cannot be played, but it can still be seen in the list and deleted.
    fn copy_unreadable(&self, old: &Path, run: &mut Run) -> io::Result<()> {
        for (name, _) in children(old) {
            if let Some(n) = name.strip_suffix(".jpg").and_then(|n| n.parse().ok()) {
                self.copy_picture(old, run, n)?;
            }
        }
        File::create_new(run.log_path(1))?;
        run.next_seq = 2;
        let unreadable = run.read(1, self.seal);
        run.segments.push(unreadable);
        run.count_unreadable();
        Ok(())
    }

    /// The size of the sealed picture. Nothing if there is no such picture.
    fn copy_picture(&self, old: &Path, run: &Run, n: u32) -> io::Result<Option<u64>> {
        let jpeg = match fs::read(old.join(format!("{n:06}.jpg"))) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            jpeg => jpeg?,
        };
        let (path, context) = run.picture(n);
        let sealed = (self.seal.close)(&jpeg, &context)?;
        let mut file = File::create(path)?;
        file.write_all(&sealed)?;
        file.sync_data()?;
        Ok(Some(sealed.len() as u64))
    }
}

impl Surface {
    pub(super) fn unknown() -> Self {
        Self {
            kind: SurfaceKind::Window,
            name: String::new(),
            app: None,
        }
    }
}

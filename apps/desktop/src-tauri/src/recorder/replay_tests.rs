use std::fs::{self, File};
use std::io::Write;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use super::super::footage::{Cover, SurfaceKind};
use super::super::kept::{KeptKind, Recording, EXPIRE_MS};
use super::super::writer::QUEUED_PICTURES;
use super::*;

const MINUTE: u64 = 60;
const BUFFER_MS: u64 = 15 * 60_000;
const PICTURE: usize = 1000;

/// Not encryption: it only checks that everything is opened as what it was sealed as.
const LABELLED: Seal = Seal {
    close: |bytes, context| Ok([context.as_bytes(), b"\0", bytes].concat()),
    open: |bytes, context| {
        let rest = bytes.strip_prefix(context.as_bytes());
        let rest = rest.and_then(|rest| rest.strip_prefix(b"\0"));
        rest.map(<[u8]>::to_vec)
            .ok_or_else(|| io::ErrorKind::InvalidData.into())
    },
};

struct Bench {
    rec: Recorder,
    now: Clock,
    wall: i64,
    root: PathBuf,
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn surface() -> Surface {
    Surface {
        kind: SurfaceKind::Window,
        name: "Test window".to_string(),
        app: None,
    }
}

fn frame() -> Grab {
    Grab::Frame {
        file: vec![7; PICTURE],
        width: 4,
        height: 3,
        seen: Seen::default(),
    }
}

impl Bench {
    fn new(limit: u64) -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "parallax-replay-test-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        Self {
            rec: Recorder::new(root.clone(), LABELLED, limit, BUFFER_MS),
            now: Clock {
                total_ms: 5_000_000,
                awake_ms: 1_000_000,
            },
            wall: 1_800_000_000_000,
            root,
        }
    }

    fn on() -> Self {
        let mut bench = Self::new(LIMIT_BYTES);
        bench.start();
        bench
    }

    fn start(&mut self) {
        self.rec
            .start(surface(), "window:1:2", self.now, self.wall)
            .unwrap();
    }

    fn pass(&mut self, ms: u64) {
        self.now.total_ms += ms;
        self.now.awake_ms += ms;
        self.wall += ms as i64;
    }

    fn sleep(&mut self, secs: u64) {
        self.now.total_ms += secs * 1000;
        self.wall += secs as i64 * 1000;
    }

    /// One picture, which the writer has not got to yet.
    fn take(&mut self, grab: Grab) {
        if let Some(tick) = self.rec.begin_tick(self.now, self.wall) {
            let saved = tick.save(&grab);
            self.rec.end_tick(tick, grab, saved);
        }
    }

    fn tick(&mut self, grab: Grab) {
        self.take(grab);
        self.house();
    }

    /// What the writer and the house do in the app, at once.
    fn house(&mut self) {
        self.rec.disk.retry();
        self.rec.disk.run_pending();
        self.rec.disk.let_go();
        self.rec.settle(self.now);
    }

    /// Lives through some time the way the app does: pictures when they are due, housekeeping every two seconds.
    fn live(&mut self, secs: u64, grab: impl Fn() -> Grab) {
        let end = self.now.total_ms + secs * 1000;
        loop {
            let id = self.rec.run_id().unwrap_or_default();
            if self.rec.next_frame(&id, self.now) == Some(Some(0)) {
                self.tick(grab());
            }
            self.rec.expire(self.now, self.wall);
            if self.now.total_ms >= end {
                return;
            }
            self.pass(1000);
        }
    }

    fn capture(&mut self, secs: u64) {
        self.live(secs, frame);
    }

    /// The tracker reports work on a project, now.
    fn work(&mut self, project: &str) -> bool {
        let began = self.rec.work(project, self.wall, self.now, self.wall);
        self.house();
        began
    }

    fn save(&mut self, minutes: u64) -> Result<u64, String> {
        let clips = self.rec.save(minutes * 60_000, self.now, self.wall)?;
        self.house();
        Ok(self.rec.captured_in(&clips, self.now))
    }

    fn stop(&mut self) {
        self.rec.stop(End::User, self.now);
        self.house();
    }

    /// The app goes away without a word and starts again after `secs`.
    fn crash(&mut self, secs: u64) {
        self.pass(secs * 1000);
        self.restart();
    }

    fn restart(&mut self) {
        self.rec.disk.run_pending();
        self.forget_and_start_again();
    }

    /// Whatever the writer has not got to is gone, as in a crash.
    fn forget_and_start_again(&mut self) {
        self.rec = Recorder::new(self.root.clone(), LABELLED, LIMIT_BYTES, BUFFER_MS);
        self.rec.load(self.now, self.wall);
    }

    /// The computer starts anew, and with it the running clock.
    fn reboot(&mut self, secs: u64) {
        self.pass(secs * 1000);
        self.now = Clock {
            total_ms: 30_000,
            awake_ms: 30_000,
        };
        self.restart();
    }

    fn list(&self) -> Vec<Recording> {
        self.rec.list(self.now)
    }

    fn only(&self) -> Recording {
        let mut list = self.list();
        assert_eq!(list.len(), 1, "{list:#?}");
        list.remove(0)
    }

    /// (seconds, what the stretch holds)
    fn cover(&self, id: &str) -> Vec<(u64, Cover)> {
        let play = self.rec.playback(id, self.now).unwrap();
        let stretches = play.stretches.iter();
        stretches
            .map(|s| ((s.to_ms - s.from_ms) / 1000, s.cover))
            .collect()
    }

    fn missing(&self) -> Option<Miss> {
        self.rec.active(self.now).unwrap().missing
    }

    fn buffered_secs(&self) -> u64 {
        self.rec.buffered_ms(self.now) / 1000
    }

    fn files(&self) -> Vec<PathBuf> {
        self.rec.disk.run_pending();
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            for (_, path) in children(dir) {
                if path.is_dir() {
                    walk(&path, out);
                } else {
                    out.push(path);
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.root, &mut out);
        out
    }

    fn pictures(&self) -> usize {
        let files = self.files();
        let is_picture = |path: &&PathBuf| path.extension().is_some_and(|e| e == "pic");
        files.iter().filter(is_picture).count()
    }

    fn footage_bytes(&self) -> u64 {
        let files = self.files().into_iter();
        files
            .filter(|path| path.starts_with(self.root.join(FOOTAGE)))
            .map(|path| fs::metadata(path).unwrap().len())
            .sum()
    }
}

#[test]
fn nothing_is_written_until_capture_is_turned_on() {
    let mut b = Bench::new(LIMIT_BYTES);
    b.rec.load(b.now, b.wall);
    b.tick(frame());
    assert!(!b.work("a"));
    b.rec.expire(b.now, b.wall);
    assert!(b.rec.active(b.now).is_none());
    assert!(b.save(15).is_err());
    assert!(b.rec.hold(true, b.now, b.wall).is_err());
    assert!(!b.root.exists());
}

#[test]
fn the_buffer_keeps_its_length_and_deletes_what_is_older() {
    let mut b = Bench::on();
    b.capture(10 * MINUTE);
    assert_eq!(b.buffered_secs(), 600);
    let before = b.pictures();
    for _ in 0..50 {
        b.capture(MINUTE);
        let secs = b.buffered_secs();
        assert!(secs <= 16 * MINUTE, "{secs}");
        assert!(b.pictures() <= 6 * 17, "{}", b.pictures());
    }
    assert!(b.buffered_secs() >= 14 * MINUTE);
    assert!(b.pictures() > before);
    assert_eq!(b.rec.used(), b.footage_bytes());
    assert!(b.list().is_empty(), "nothing is kept unasked");
}

#[test]
fn a_clip_holds_the_last_minutes_and_outlives_the_buffer() {
    let mut b = Bench::on();
    b.capture(12 * MINUTE);
    let captured = b.save(5).unwrap();
    b.capture(40 * MINUTE);

    let clip = b.only();
    assert_eq!(clip.kind, KeptKind::Clip);
    assert_eq!(clip.captured_ms, captured);
    // Whole segments: up to a minute more than asked, never less, and nothing from after saving.
    assert!((290_000..=360_000).contains(&captured), "{captured}");
    assert_eq!(clip.length_ms, captured);
    assert_eq!(
        (clip.expires_at, clip.ongoing, clip.end),
        (None, false, None)
    );
    assert_eq!(b.cover(&clip.id), [(captured / 1000, Cover::Captured)]);
    let play = b.rec.playback(&clip.id, b.now).unwrap();
    for frame in &play.frames {
        let picture = b.rec.picture(&clip.id, frame.n).unwrap().open().unwrap();
        assert_eq!(picture, vec![7; PICTURE]);
    }
}

#[test]
fn saving_more_than_there_is_gives_only_what_there_is() {
    let mut b = Bench::on();
    b.capture(2 * MINUTE);
    assert_eq!(b.save(15).unwrap(), 120_000);
    let clip = b.only();
    assert_eq!(
        clip.started_at,
        Some(b.wall - 120_000),
        "not before capture began"
    );
}

#[test]
fn a_session_longer_than_the_buffer_keeps_its_start() {
    let mut b = Bench::on();
    b.capture(12 * MINUTE);
    let began = b.wall;
    assert!(b.work("parallax"));
    for _ in 0..12 {
        b.capture(10 * MINUTE);
        assert!(!b.work("parallax"), "it is still the same one");
    }
    let ended = b.wall;
    b.capture(60 * MINUTE);

    let session = b.only();
    assert_eq!(session.kind, KeptKind::Session);
    assert_eq!(session.projects, ["parallax"]);
    assert!(!session.ongoing);
    assert_eq!(session.end, None);
    let started = session.started_at.unwrap();
    let last = started + session.length_ms as i64;
    // Ten minutes before the first sign until ten after the last, in whole segments.
    assert!((began - 660_000..=began - 590_000).contains(&started));
    assert!((ended + 590_000..=ended + 660_000).contains(&last));
    assert_eq!(session.captured_ms, session.length_ms, "without a gap");
    assert_eq!(session.expires_at, Some(last + EXPIRE_MS));
    // The rest of the hour after it went the way of the buffer.
    assert!(b.buffered_secs() <= 16 * MINUTE);
    assert_eq!(b.rec.used(), b.footage_bytes());
}

#[test]
fn quiet_reading_inside_a_session_stays_and_a_longer_break_begins_a_new_one() {
    let mut b = Bench::on();
    b.work("a");
    b.capture(19 * MINUTE);
    b.work("b");
    assert_eq!(b.only().projects, ["a", "b"]);
    assert_eq!(b.only().captured_ms, 19 * 60_000);
    b.capture(50 * MINUTE);
    b.work("a");
    let sessions = b.list();
    assert_eq!(sessions.len(), 2);
    assert!(sessions[0].ongoing && !sessions[1].ongoing);
}

#[test]
fn five_seconds_of_capture_can_be_saved() {
    let mut b = Bench::on();
    b.capture(5);
    b.stop();
    assert_eq!(b.save(15).unwrap(), 4_000);
    let clip = b.only();
    assert_eq!((clip.frames, clip.end), (3, Some(End::User)));
    assert_eq!(b.cover(&clip.id), [(4, Cover::Captured), (1, Cover::Edge)]);
}

#[test]
fn a_five_second_session_in_the_buffer_gets_its_own_pictures() {
    let mut b = Bench::on();
    b.capture(3 * MINUTE + 4);
    let began = b.now.total_ms;
    assert!(b.work("a"));
    b.capture(5);
    let run = b.rec.runs.last().unwrap();
    let from = began - run.origin_ms as u64;
    let frames = run.segments.iter().flat_map(Segment::frames);
    let during = frames.filter(|(_, t)| (from..=from + 5_000).contains(t));
    assert_eq!(during.count(), 3);
    // The tracker says nothing more, and the buffer moves on.
    b.capture(60 * MINUTE);
    let session = b.only();
    assert!(session.captured_ms >= 13 * 60_000);
    assert!(!session.ongoing);
}

#[test]
fn a_sign_that_comes_after_capture_ended_still_finds_the_footage() {
    let mut b = Bench::on();
    let at = b.wall + 3_000;
    b.capture(5);
    b.stop();
    b.pass(4_000);
    assert!(!b.rec.work("a", at, b.now, b.wall), "capture is off");
    let session = b.only();
    assert_eq!((session.kind, session.frames), (KeptKind::Session, 3));
    // The same line of the log again changes nothing.
    let rev = b.rec.kept_rev();
    b.rec.work("a", at, b.now, b.wall);
    assert_eq!(b.rec.kept_rev(), rev);
}

#[test]
fn work_from_long_before_capture_keeps_nothing() {
    let mut b = Bench::on();
    b.capture(MINUTE);
    b.rec.work("a", b.wall - 12 * 60_000, b.now, b.wall);
    assert!(b.list().is_empty());
}

#[test]
fn a_pause_is_a_gap_and_nothing_is_captured_in_it() {
    let mut b = Bench::on();
    b.capture(30);
    b.pass(4_000);
    b.rec.pause(b.now);
    let pictures = b.pictures();
    assert!(!b.rec.hurry(b.now, Why::Save), "not even for saving");
    b.capture(MINUTE);
    assert_eq!(b.pictures(), pictures);
    b.rec.resume(b.now);
    b.capture(20);
    b.save(15).unwrap();
    let clip = b.only();
    assert_eq!(
        b.cover(&clip.id),
        [
            (30, Cover::Captured),
            (4, Cover::Edge),
            (60, Cover::Paused),
            (20, Cover::Captured)
        ]
    );
    assert_eq!(clip.captured_ms, 50_000);
}

#[test]
fn a_session_goes_on_after_a_pause_but_the_buffer_still_ages_in_it() {
    let mut b = Bench::on();
    b.capture(2 * MINUTE);
    b.rec.pause(b.now);
    b.capture(20 * MINUTE);
    assert_eq!((b.buffered_secs(), b.pictures()), (0, 0));
    b.rec.resume(b.now);
    b.capture(MINUTE);
    assert_eq!(b.buffered_secs(), 60);

    b.work("a");
    b.rec.pause(b.now);
    b.capture(5 * MINUTE);
    b.rec.resume(b.now);
    b.capture(2 * MINUTE);
    let session = b.only();
    assert!(session.ongoing);
    assert_eq!(session.captured_ms, 180_000);
}

#[test]
fn a_picture_taken_before_a_pause_or_stop_is_thrown_away() {
    let pause = |b: &mut Bench| b.rec.pause(b.now);
    let pause_and_resume = |b: &mut Bench| {
        b.rec.pause(b.now);
        b.rec.resume(b.now);
    };
    for change in [pause, pause_and_resume, Bench::stop] {
        let mut b = Bench::on();
        let tick = b.rec.begin_tick(b.now, b.wall).unwrap();
        let picture = frame();
        // Also when it is on the disk by then.
        let saved = tick.save(&picture);
        assert!(b.rec.wants(&tick));
        change(&mut b);
        assert!(!b.rec.wants(&tick));
        b.rec.end_tick(tick, picture, saved);
        assert_eq!(b.pictures(), 0);
        assert!(b.save(15).is_err());
    }
}

#[test]
fn a_picture_read_too_long_after_it_was_asked_for_is_not_kept() {
    let mut b = Bench::on();
    let asked = b.now.total_ms;
    let read_after = |ms: u64| Grab::Frame {
        file: vec![7; PICTURE],
        width: 4,
        height: 3,
        seen: Seen {
            read_ms: asked + ms,
            ..Seen::default()
        },
    };
    let tick = b.rec.begin_tick(b.now, b.wall).unwrap();
    assert!(matches!(
        tick.in_time(read_after(3_000)),
        Grab::Frame { .. }
    ));
    let late = tick.in_time(read_after(3_001));
    let saved = tick.save(&late);
    b.rec.end_tick(tick, late, saved);
    assert_eq!(b.missing(), Some(Miss::Stalled));
    assert_eq!(b.pictures(), 0);
}

#[test]
fn a_picture_that_cannot_be_saved_ends_capture_and_says_so() {
    let mut b = Bench::on();
    b.capture(20);
    let tick = b.rec.begin_tick(b.now, b.wall).unwrap();
    b.rec.end_tick(tick, frame(), Err(Unsaved::Failed));
    assert!(b.rec.active(b.now).is_none());
    assert_eq!(b.rec.ended(), Some(End::WriteFailed));
    assert!(
        b.save(15).is_ok(),
        "what was there before can still be saved"
    );
    b.rec.dismiss();
    assert_eq!(b.rec.ended(), None);
}

#[test]
fn sleep_and_a_locked_screen_are_named_and_capture_goes_on_after_them() {
    let mut b = Bench::on();
    b.capture(20);
    b.sleep(120);
    b.capture(20);
    b.pass(1_000);
    b.live(5 * MINUTE, || Grab::Miss(Miss::Locked));
    assert_eq!(b.missing(), Some(Miss::Locked));
    b.pass(1_000);
    b.capture(20);
    assert_eq!(b.missing(), None);
    b.save(15).unwrap();
    let cover = b.cover(&b.only().id);
    let kinds: Vec<Cover> = cover.iter().map(|c| c.1).collect();
    assert_eq!(
        kinds,
        [
            Cover::Captured,
            Cover::Missing(Miss::Asleep),
            Cover::Captured,
            Cover::Missing(Miss::Locked),
            Cover::Captured
        ]
    );
    assert!((118..=122).contains(&cover[1].0), "{cover:?}");
    assert!((300..=312).contains(&cover[3].0), "{cover:?}");
}

#[test]
fn a_night_behind_the_lock_screen_is_one_line_and_leaves_no_footage() {
    let mut b = Bench::on();
    b.capture(MINUTE);
    b.live(8 * 3600, || Grab::Miss(Miss::Locked));
    assert_eq!(b.buffered_secs(), 0);
    assert_eq!(b.pictures(), 0);
    assert!(b.save(15).is_err());
    b.capture(MINUTE);
    let captured = b.save(15).unwrap();
    assert!((50_000..=60_000).contains(&captured), "{captured}");
}

#[test]
fn a_late_picture_does_not_vouch_for_the_time_before_it() {
    let mut b = Bench::on();
    b.tick(frame());
    b.pass(40_000);
    b.tick(frame());
    b.save(15).unwrap();
    let clip = b.only();
    assert_eq!(b.cover(&clip.id), [(40, Cover::Missing(Miss::Stalled))]);
    assert_eq!(clip.captured_ms, 0);
}

#[test]
fn a_closed_window_ends_capture_and_what_was_buffered_can_still_be_saved() {
    let mut b = Bench::on();
    b.capture(MINUTE);
    b.pass(1_000);
    b.tick(Grab::Gone);
    assert!(b.rec.active(b.now).is_none());
    assert_eq!(b.rec.ended(), Some(End::WindowClosed));
    b.capture(5 * MINUTE);
    assert_eq!(b.buffered_secs(), 60);
    b.save(15).unwrap();
    assert_eq!(b.only().end, Some(End::WindowClosed));
    b.capture(15 * MINUTE);
    assert_eq!(b.buffered_secs(), 0, "the buffer ages while capture is off");
}

#[test]
fn a_crash_leaves_what_was_captured_and_no_more() {
    let mut b = Bench::on();
    b.capture(2 * MINUTE);
    let run = b.rec.runs.last().unwrap();
    let log = run.log_path(run.segments.last().unwrap().seq);
    // The first is what an earlier version could leave.
    let unlogged = [run.dir.join("next.tmp"), run.picture(900).0];
    // Cut off in the middle of a line, with pictures no line speaks of.
    let mut file = File::options().append(true).open(log).unwrap();
    file.write_all(&[90, 0, 0, 0, 1, 2, 3]).unwrap();
    for path in &unlogged {
        fs::write(path, [7; 100]).unwrap();
    }

    b.crash(5 * MINUTE);
    assert!(b.rec.active(b.now).is_none(), "it must not resume itself");
    assert!(unlogged.iter().all(|path| !path.exists()));
    assert_eq!(b.buffered_secs(), 120);
    assert_eq!(b.save(15).unwrap(), 120_000);
    let clip = b.only();
    assert_eq!(
        clip.length_ms, 120_000,
        "the time after the crash is not in it"
    );
    b.crash(20 * MINUTE);
    assert_eq!(b.only().captured_ms, 120_000);
    assert_eq!(b.rec.used(), b.footage_bytes());
}

#[test]
fn a_session_cut_off_by_a_crash_stays_and_says_so() {
    let mut b = Bench::on();
    b.work("a");
    b.capture(40 * MINUTE / 2);
    b.work("a");
    b.capture(5 * MINUTE);
    b.crash(3 * 3600);
    let session = b.only();
    assert_eq!(session.captured_ms, 25 * 60_000, "with its start");
    assert_eq!(
        (session.end, session.ongoing),
        (Some(End::Interrupted), false)
    );
    assert_eq!(session.projects, ["a"]);
}

#[test]
fn footage_older_than_the_buffer_goes_at_the_next_start_also_after_a_reboot() {
    let mut b = Bench::on();
    b.capture(3 * MINUTE);
    b.reboot(5 * MINUTE);
    assert_eq!(b.buffered_secs(), 180);
    b.reboot(20 * MINUTE);
    assert_eq!((b.buffered_secs(), b.pictures()), (0, 0));
}

#[test]
fn footage_dated_in_the_future_is_not_kept_for_ever() {
    let mut b = Bench::on();
    b.capture(MINUTE);
    b.wall -= 24 * 3_600_000;
    b.restart();
    assert_eq!(b.pictures(), 0);
}

#[test]
fn a_missing_or_altered_picture_is_never_counted_as_captured() {
    let mut b = Bench::on();
    b.capture(MINUTE);
    b.save(15).unwrap();
    let run = b.rec.runs.last().unwrap();
    let (last, _) = run
        .segments
        .iter()
        .flat_map(Segment::frames)
        .last()
        .unwrap();
    fs::remove_file(run.picture(last - 1).0).unwrap();
    fs::write(run.picture(1).0, b"something else of any length").unwrap();
    b.crash(10);
    let clip = b.only();
    assert!(clip.captured_ms < 60_000 - 20_000, "{}", clip.captured_ms);
    let lost = Cover::Missing(Miss::Lost);
    assert_eq!(b.cover(&clip.id)[0].1, lost);
    assert_eq!(b.cover(&clip.id).last().unwrap().1, lost);
    assert!(b.rec.picture(&clip.id, 1).is_err());
}

#[test]
fn a_swapped_picture_does_not_open() {
    let mut b = Bench::on();
    b.capture(10);
    b.save(15).unwrap();
    let id = b.only().id;
    let run = b.rec.runs.last().unwrap();
    fs::copy(run.picture(1).0, run.picture(2).0).unwrap();
    assert!(b.rec.picture(&id, 1).unwrap().open().is_ok());
    assert!(b.rec.picture(&id, 2).unwrap().open().is_err());
}

#[test]
fn the_buffer_makes_way_at_the_limit_and_what_is_kept_does_not() {
    // Room for about five minutes of pictures.
    let mut b = Bench::new(50_000);
    b.start();
    b.capture(12 * MINUTE);
    assert!(
        b.rec.active(b.now).is_some(),
        "the oldest of the buffer goes first"
    );
    assert!(b.rec.used() <= 50_000);
    let secs = b.buffered_secs();
    assert!((60..=5 * MINUTE).contains(&secs), "{secs}");

    b.save(15).unwrap();
    let clip = b.only();
    b.rec.hold(true, b.now, b.wall).unwrap();
    b.capture(12 * MINUTE);
    assert!(b.rec.active(b.now).is_none());
    assert_eq!(b.rec.ended(), Some(End::StorageFull));
    assert!(b.rec.used() <= 50_000 + 1_000, "{}", b.rec.used());
    let kept = b.list();
    assert_eq!(kept.len(), 2);
    assert_eq!(
        kept[1].captured_ms, clip.captured_ms,
        "nothing kept was touched"
    );
    assert_eq!(kept[0].end, Some(End::StorageFull));

    b.rec.expire(b.now, b.wall);
    assert!(b.rec.start(surface(), "window:1:2", b.now, b.wall).is_err());
    b.rec.delete(&kept[0].id).unwrap();
    b.start();
}

#[test]
fn sessions_go_after_a_week_unless_the_user_keeps_them() {
    let mut b = Bench::on();
    b.capture(MINUTE);
    b.work("a");
    b.stop();
    let id = b.only().id;
    b.crash(6 * 24 * 3600);
    b.rec.set_forever(&id, true).unwrap();
    assert_eq!(b.only().expires_at, None);
    b.crash(3 * 24 * 3600);
    assert_eq!(b.only().id, id);
    b.rec.set_forever(&id, false).unwrap();
    assert!(b.rec.expire(b.now, b.wall));
    assert!(b.list().is_empty());
    assert_eq!((b.pictures(), b.rec.used()), (0, 0));
}

#[test]
fn deleting_takes_the_footage_at_once_except_what_something_else_needs() {
    let mut b = Bench::on();
    b.capture(5 * MINUTE);
    b.save(2).unwrap();
    let short = b.only().id;
    b.save(5).unwrap();
    let long = b.list().into_iter().find(|r| r.id != short).unwrap();
    b.rec.delete(&long.id).unwrap();
    let left = b.only();
    assert_eq!(left.id, short);
    assert!(b.rec.picture(&short, 28).unwrap().open().is_ok());
    assert_eq!(b.buffered_secs(), left.captured_ms / 1000);
    b.rec.delete(&short).unwrap();
    assert_eq!((b.pictures(), b.buffered_secs()), (0, 0));
    assert_eq!(b.rec.used(), b.footage_bytes());
    // Capture itself is still on.
    b.capture(20);
    assert!(b.save(15).is_ok());
}

#[test]
fn a_running_session_can_be_deleted_and_only_what_follows_is_kept() {
    let mut b = Bench::on();
    b.work("a");
    b.capture(3 * MINUTE);
    b.rec.delete(&b.only().id).unwrap();
    assert_eq!(b.pictures(), 0);
    b.capture(MINUTE);
    b.work("a");
    let captured = b.only().captured_ms;
    assert!((50_000..=60_000).contains(&captured), "{captured}");
}

#[test]
fn a_picture_asked_for_before_keeping_began_can_still_be_listed() {
    let mut b = Bench::on();
    b.capture(MINUTE);
    b.pass(10_000);
    let tick = b.rec.begin_tick(b.now, b.wall).unwrap();
    b.pass(100);
    b.rec.hold(true, b.now, b.wall).unwrap();
    let grab = frame();
    let saved = tick.save(&grab);
    b.rec.end_tick(tick, grab, saved);
    assert_eq!(b.rec.list(b.now).len(), 1);
}

#[test]
fn keeping_from_now_on_leaves_out_what_was_before_and_after() {
    let mut b = Bench::on();
    b.capture(5 * MINUTE);
    b.rec.hold(true, b.now, b.wall).unwrap();
    let from = b.wall;
    assert_eq!(b.rec.keeping(b.now)[0].kind, KeptKind::Manual);
    b.capture(30 * MINUTE);
    b.rec.hold(false, b.now, b.wall).unwrap();
    assert!(b.rec.keeping(b.now).is_empty());
    b.capture(30 * MINUTE);
    let kept = b.only();
    assert_eq!((kept.kind, kept.expires_at), (KeptKind::Manual, None));
    assert_eq!((kept.started_at, kept.length_ms), (Some(from), 30 * 60_000));
    assert_eq!(kept.end, None);
}

#[test]
fn something_kept_without_a_single_picture_is_dropped() {
    let mut b = Bench::on();
    b.rec.hold(true, b.now, b.wall).unwrap();
    b.live(5, || Grab::Miss(Miss::Hidden));
    b.rec.hold(false, b.now, b.wall).unwrap();
    b.rec.expire(b.now, b.wall);
    assert!(b.list().is_empty());
}

#[test]
fn turning_sessions_off_ends_the_running_one() {
    let mut b = Bench::on();
    b.work("a");
    b.capture(2 * MINUTE);
    b.rec.end_sessions();
    b.capture(40 * MINUTE);
    assert_eq!(b.only().captured_ms, 120_000);
}

#[test]
fn turning_capture_off_and_on_again_makes_two_clips() {
    let mut b = Bench::on();
    b.capture(MINUTE);
    b.stop();
    b.pass(30_000);
    b.start();
    b.capture(MINUTE);
    assert_eq!(b.save(15).unwrap(), 120_000);
    let clips = b.list();
    assert_eq!(clips.len(), 2);
    assert!(clips.iter().all(|clip| clip.captured_ms == 60_000));
}

#[test]
fn quitting_deletes_the_buffer_and_nothing_that_was_kept() {
    let mut b = Bench::on();
    b.capture(5 * MINUTE);
    b.save(1).unwrap();
    b.capture(5 * MINUTE);
    b.rec.stop(End::AppQuit, b.now);
    b.rec.discard();
    let clip = b.only();
    assert_eq!(b.pictures(), clip.frames as usize);
    b.crash(3600);
    let after = b.only();
    assert_eq!((after.captured_ms, after.end), (clip.captured_ms, None));
}

#[test]
fn footage_that_no_longer_opens_can_still_be_seen_and_deleted() {
    let mut b = Bench::on();
    b.work("secret");
    b.capture(2 * MINUTE);
    b.stop();
    let nothing_opens = Seal {
        open: |_, _| Err(io::ErrorKind::InvalidData.into()),
        ..LABELLED
    };
    b.rec = Recorder::new(b.root.clone(), nothing_opens, LIMIT_BYTES, BUFFER_MS);
    b.rec.load(b.now, b.wall);
    let recording = b.only();
    assert_eq!((recording.end, recording.frames), (Some(End::Damaged), 0));
    assert_eq!((recording.started_at, recording.captured_ms), (None, 0));
    assert!(recording.projects.is_empty());
    assert!(recording.expires_at.is_some());
    b.rec.delete(&recording.id).unwrap();
    assert_eq!(b.pictures(), 0);
}

#[test]
fn ids_cannot_reach_outside_and_pictures_only_come_from_their_recording() {
    let mut b = Bench::on();
    b.capture(5 * MINUTE);
    b.save(1).unwrap();
    let id = b.only().id;
    for bad in ["", "..", "../x", "a", "C:\\", "2026/12"] {
        assert!(!valid_id(bad));
        assert!(b.rec.delete(bad).is_err());
        assert!(b.rec.picture(bad, 1).is_err());
    }
    assert!(
        b.rec.picture(&id, 1).is_err(),
        "that one is only in the buffer"
    );
    assert!(b.rec.start(surface(), "window:1:2", b.now, b.wall).is_err());
}

#[test]
fn pictures_are_due_every_ten_seconds_without_drifting() {
    let mut b = Bench::on();
    let id = b.rec.run_id().unwrap();
    b.capture(12);
    let due = b.rec.next_frame(&id, b.now).unwrap().unwrap();
    b.pass(due + 300);
    b.tick(frame());
    assert_eq!(b.rec.next_frame(&id, b.now), Some(Some(9_700)));
    b.rec.pause(b.now);
    assert_eq!(b.rec.next_frame(&id, b.now), Some(None));
    b.stop();
    assert_eq!(b.rec.next_frame(&id, b.now), None);
}

#[test]
fn saving_can_wait_for_a_picture_of_this_moment() {
    let mut b = Bench::on();
    b.capture(35);
    let asked = b.now;
    assert!(b.rec.hurry(asked, Why::Save));
    assert!(!b.rec.is_settled(asked));
    b.pass(50);
    b.tick(frame());
    assert!(b.rec.is_settled(asked));
    b.rec.pause(b.now);
    b.pass(50);
    assert!(b.rec.is_settled(b.now), "no picture will come");
}

#[test]
fn the_page_reads_what_a_stretch_holds_as_one_word() {
    let words = |cover: Cover| serde_json::to_value(cover).unwrap();
    assert_eq!(words(Cover::Captured), "captured");
    assert_eq!(words(Cover::Missing(Miss::NotResponding)), "not_responding");
}

#[test]
fn keeping_from_inside_a_gap_says_what_the_gap_was() {
    let mut b = Bench::on();
    b.capture(MINUTE);
    b.rec.pause(b.now);
    b.capture(MINUTE);
    b.rec.hold(true, b.now, b.wall).unwrap();
    b.capture(MINUTE);
    b.rec.resume(b.now);
    b.capture(10);
    b.rec.hold(false, b.now, b.wall).unwrap();
    let paused = b.only().id;
    assert_eq!(
        b.cover(&paused),
        [(60, Cover::Paused), (10, Cover::Captured)]
    );
    b.rec.delete(&paused).unwrap();

    let locked = || Grab::Miss(Miss::Locked);
    b.live(MINUTE, locked);
    b.rec.hold(true, b.now, b.wall).unwrap();
    b.live(MINUTE, locked);
    b.capture(20);
    let cover = b.cover(&b.only().id);
    assert_eq!(cover.len(), 2, "{cover:?}");
    assert_eq!(cover[0].1, Cover::Missing(Miss::Locked));
    assert_eq!(cover[1].1, Cover::Captured);
}

#[test]
fn two_captures_in_one_second_get_their_own_folders() {
    let mut b = Bench::on();
    b.tick(frame());
    b.stop();
    b.start();
    b.tick(frame());
    assert_eq!(b.rec.runs.len(), 2);
    assert_ne!(b.rec.runs[0].id, b.rec.runs[1].id);
    assert_eq!(b.pictures(), 2);
}

#[test]
fn footage_that_no_longer_opens_still_counts_towards_the_limit() {
    let mut b = Bench::on();
    b.rec.hold(true, b.now, b.wall).unwrap();
    b.capture(3 * MINUTE);
    b.stop();
    for segment in &b.rec.runs[0].segments {
        fs::write(b.rec.runs[0].log_path(segment.seq), "nonsense").unwrap();
    }
    b.crash(1);
    assert_eq!(b.only().end, Some(End::Damaged));
    assert!(b.pictures() > 15);
    assert_eq!(b.rec.used(), b.footage_bytes());
    b.rec.delete(&b.only().id).unwrap();
    assert_eq!((b.pictures(), b.rec.used()), (0, 0));
}

/// The limit was higher in earlier versions. Someone who holds more than the new one loses nothing to it.
#[test]
fn what_is_held_above_a_lowered_limit_neither_stops_capture_nor_goes() {
    let mut b = Bench::on();
    b.rec.hold(true, b.now, b.wall).unwrap();
    b.capture(3 * MINUTE);
    b.stop();
    let (held, pictures) = (b.rec.used(), b.pictures());
    // A later version starts, with a limit below what is held.
    b.rec.disk.run_pending();
    b.rec = Recorder::new(b.root.clone(), LABELLED, held / 2, BUFFER_MS);
    b.rec.load(b.now, b.wall);
    b.rec.allow_for_what_is_held(held * 4);
    assert_eq!(b.rec.limit(), held * 4);
    b.start();
    b.capture(MINUTE);
    b.stop();
    assert_eq!(b.rec.ended(), None);
    assert!(b.pictures() > pictures);
}

/// Otherwise the limit would rise with every start of the app, up to the former one.
#[test]
fn filling_up_to_the_limit_does_not_raise_it_at_the_next_start() {
    let limit = 20 * PICTURE as u64;
    let mut b = Bench::new(limit);
    b.start();
    b.rec.hold(true, b.now, b.wall).unwrap();
    b.capture(5 * MINUTE);
    assert_eq!(b.rec.ended(), Some(End::StorageFull));
    // A log line or two past it.
    assert!(b.rec.used() > limit);
    for _ in 0..3 {
        b.rec.disk.run_pending();
        b.rec = Recorder::new(b.root.clone(), LABELLED, limit, BUFFER_MS);
        b.rec.load(b.now, b.wall);
        b.rec.allow_for_what_is_held(limit * 2);
        assert_eq!(b.rec.limit(), limit);
    }
}

/// A recording as the recorder left it before there was a buffer: plain pictures and one log.
fn old_recording(b: &Bench, id: &str, lines: &[&str], pictures: u32) -> PathBuf {
    let dir = b.root.join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("log.jsonl"), lines.join("\n")).unwrap();
    for n in 1..=pictures {
        fs::write(dir.join(format!("{n:06}.jpg")), [n as u8; 50]).unwrap();
    }
    dir
}

const OLD_START: &str = r#"{"event":"start","version":1,"started_at":1799000000000,"interval_ms":10000,"surface":{"kind":"window","name":"Old","app":"Editor"}}"#;

#[test]
fn recordings_from_before_the_buffer_are_kept_and_no_longer_plain() {
    let mut b = Bench::new(LIMIT_BYTES);
    let lines = [
        OLD_START,
        r#"{"event":"frame","t":0,"n":1,"width":4,"height":3}"#,
        r#"{"event":"frame","t":10000,"n":2,"width":4,"height":3}"#,
        r#"{"event":"pause","t":12000,"by":"auto"}"#,
        r#"{"event":"resume","t":70000}"#,
        r#"{"event":"frame","t":70000,"n":3,"width":4,"height":3}"#,
        r#"{"event":"frame","t":80000,"n":4,"width":4,"height":3}"#,
        r#"{"event":"frame","t":90000,"n":5,"width":4,"height":3}"#,
        r#"{"event":"stop","t":95000,"reason":"user"}"#,
    ];
    let dir = old_recording(&b, "20270103-010000", &lines, 4);
    // One line longer is one that is not finished: that recording was cut off.
    let cut_off = old_recording(&b, "20270103-020000", &lines[..3], 2);
    b.restart();

    assert!(!dir.exists() && !cut_off.exists());
    let list = b.list();
    assert_eq!(list.len(), 2);
    let whole = list.iter().find(|r| r.frames == 4).unwrap();
    assert_eq!((whole.kind, whole.expires_at), (KeptKind::Manual, None));
    assert_eq!(whole.end, Some(End::User));
    assert_eq!(whole.started_at, Some(1_799_000_000_000));
    assert_eq!(whole.surface.as_ref().unwrap().name, "Old");
    assert_eq!(
        b.cover(&whole.id),
        [
            (10, Cover::Captured),
            (2, Cover::Edge),
            (58, Cover::Paused),
            (10, Cover::Captured),
            // Its fifth picture was not there any more.
            (15, Cover::Missing(Miss::Lost)),
        ]
    );
    let picture = b.rec.picture(&whole.id, 3).unwrap();
    assert_eq!(picture.open().unwrap(), [3; 50]);
    let other = list.iter().find(|r| r.id != whole.id).unwrap();
    assert_eq!((other.frames, other.end), (2, Some(End::Interrupted)));

    // The next start finds them where they are now.
    b.restart();
    assert_eq!(b.list().len(), 2);
    assert_eq!(b.rec.used(), b.footage_bytes());
}

#[test]
fn an_old_recording_without_a_readable_log_can_still_be_seen_and_deleted() {
    let mut b = Bench::new(LIMIT_BYTES);
    let dir = old_recording(&b, "20270103-010000", &["{\"event\":"], 3);
    b.restart();
    assert!(!dir.exists());
    let recording = b.only();
    assert_eq!(recording.end, Some(End::Damaged));
    assert_eq!(b.pictures(), 3);
    b.rec.delete(&recording.id).unwrap();
    assert_eq!((b.pictures(), b.rec.used()), (0, 0));
}

#[test]
fn an_old_recording_that_cannot_be_sealed_stays_as_it_was() {
    let b = Bench::new(LIMIT_BYTES);
    let first = r#"{"event":"frame","t":0,"n":1,"width":4,"height":3}"#;
    let dir = old_recording(&b, "20270103-010000", &[OLD_START, first], 1);
    let nothing_seals = Seal {
        close: |_, _| Err(io::ErrorKind::Unsupported.into()),
        ..LABELLED
    };
    let mut rec = Recorder::new(b.root.clone(), nothing_seals, LIMIT_BYTES, BUFFER_MS);
    rec.load(b.now, b.wall);
    assert!(rec.list(b.now).is_empty());
    assert!(dir.join("000001.jpg").exists());
    assert_eq!((b.pictures(), rec.used()), (0, 0));
}

/// Every picture with the reason it was taken for, and when, in seconds since the first
fn shots(b: &Bench, id: &str) -> Vec<(u64, Why)> {
    let frames = b.rec.playback(id, b.now).unwrap().frames.into_iter();
    frames
        .map(|frame| (frame.t_ms / 1000, frame.shot.unwrap().why))
        .collect()
}

#[test]
fn the_beginning_a_resume_and_the_end_have_their_own_pictures() {
    let mut b = Bench::on();
    b.capture(14);
    b.rec.pause(b.now);
    let paused = b.pictures();
    b.pass(30_000);
    assert_eq!(b.pictures(), paused, "a pause takes none");
    b.rec.resume(b.now);
    b.capture(13);
    // What the app does before it turns capture off.
    assert!(b.rec.hurry(b.now, Why::End));
    b.tick(frame());
    b.stop();
    b.save(15).unwrap();
    let clip = b.only();
    let shots = shots(&b, &clip.id);
    let special: Vec<(u64, Why)> = shots
        .into_iter()
        .filter(|(_, why)| *why != Why::Interval)
        .collect();
    assert_eq!(
        special,
        [(0, Why::Start), (44, Why::Resume), (57, Why::End)]
    );
    assert_eq!(clip.end, Some(End::User));
    assert_eq!(b.cover(&clip.id).last(), Some(&(13, Cover::Captured)));
}

#[test]
fn another_window_in_front_is_seen_soon_and_never_left_out() {
    let mut b = Bench::on();
    b.capture(33);
    let before = b.pictures();
    // Three changes in a row: the last one is still on the screen when its picture is taken.
    for _ in 0..3 {
        b.rec.context_changed(b.now);
        b.capture(1);
    }
    b.capture(3);
    let taken = b.pictures() - before;
    assert!((2..=3).contains(&taken), "{taken}");
    b.save(15).unwrap();
    let id = b.only().id;
    let context = shots(&b, &id).into_iter().filter(|s| s.1 == Why::Context);
    let context: Vec<u64> = context.map(|s| s.0).collect();
    assert!(context.windows(2).all(|w| w[1] - w[0] >= 2), "{context:?}");
    assert!(context.contains(&33), "the first one at once: {context:?}");

    // A window that changes all the time costs at most a picture every two seconds.
    let before = b.pictures();
    for _ in 0..60 {
        b.rec.context_changed(b.now);
        b.capture(1);
    }
    assert!(b.pictures() - before <= 31, "{}", b.pictures() - before);

    b.rec.pause(b.now);
    let before = b.pictures();
    b.rec.context_changed(b.now);
    b.capture(20);
    assert_eq!(b.pictures(), before, "not while paused");
}

#[test]
fn a_change_does_not_take_the_place_of_a_picture_someone_waits_for() {
    let mut b = Bench::on();
    b.capture(35);
    b.rec.hurry(b.now, Why::Save);
    b.rec.context_changed(b.now);
    assert_eq!(b.rec.begin_tick(b.now, b.wall).unwrap().why, Why::Save);
}

#[test]
fn nothing_is_captured_while_an_excluded_app_is_there() {
    let mut b = Bench::on();
    b.capture(20);
    b.pass(1_000);
    b.live(30, || Grab::Private("Signal".to_string()));
    let active = b.rec.active(b.now).unwrap();
    assert_eq!(active.missing, Some(Miss::Private));
    assert_eq!(active.private_app.as_deref(), Some("Signal"));
    // Which app it was is only told, never written down.
    let written = b.files().into_iter().map(|path| fs::read(path).unwrap());
    assert!(!written
        .flatten()
        .collect::<Vec<u8>>()
        .windows(6)
        .any(|w| w == b"Signal"));
    b.pass(1_000);
    b.capture(20);
    assert_eq!(b.rec.active(b.now).unwrap().private_app, None);
    b.save(15).unwrap();
    let kinds: Vec<Cover> = b.cover(&b.only().id).iter().map(|c| c.1).collect();
    let private = Cover::Missing(Miss::Private);
    assert_eq!(kinds, [Cover::Captured, private, Cover::Captured]);

    // One that is excluded while a picture is being taken is not in the footage either.
    let pictures = b.pictures();
    let tick = b.rec.begin_tick(b.now, b.wall).unwrap();
    let saved = tick.save(&frame());
    b.rec.exclusions_changed(b.now);
    b.rec.end_tick(tick, frame(), saved);
    assert_eq!(b.pictures(), pictures);
}

#[test]
fn a_clock_that_is_set_gets_a_new_mapping_and_changes_no_length() {
    let mut b = Bench::on();
    let began = b.wall;
    b.capture(30);
    b.wall -= 3_600_000;
    b.capture(30);
    // Small corrections happen all the time and are not worth a new one.
    b.wall += 300;
    b.capture(30);
    b.save(15).unwrap();
    let clip = b.only();
    assert_eq!((clip.length_ms, clip.captured_ms), (90_000, 90_000));
    assert_eq!(clip.started_at, Some(began));

    let check = |b: &Bench| {
        let play = b.rec.playback(&b.only().id, b.now).unwrap();
        let source = play.source.unwrap();
        let clocks: Vec<(u64, u32, i64)> = source
            .clocks
            .iter()
            .map(|c| (c.t_ms, c.map.revision, c.map.wall_ms))
            .collect();
        assert_eq!(clocks.len(), 2, "{clocks:?}");
        assert_eq!(clocks[0], (0, 1, began));
        let (t, revision, wall) = clocks[1];
        assert_eq!((revision, wall), (2, began + t as i64 - 3_600_000));
        assert_eq!(source.origin.mono_ms, 5_000_000);
        let last = play.frames.last().unwrap().clone();
        let shot = last.shot.unwrap();
        assert_eq!(shot.wall_ms, began + 90_000 - 3_600_000 + 300);
    };
    check(&b);
    // The footage is as old as it is, whatever the clock said when it began.
    b.crash(MINUTE);
    check(&b);
    assert_eq!(b.buffered_secs(), 90);
}

#[test]
fn pictures_whose_content_never_reached_the_disk_are_not_claimed() {
    let mut b = Bench::on();
    b.capture(60);
    b.save(15).unwrap();
    let id = b.only().id;
    let before = b.only();
    let run = &b.rec.runs[0];
    let last = run
        .segments
        .iter()
        .flat_map(Segment::frames)
        .last()
        .unwrap()
        .0;
    // A power cut can leave a file with its length and only zeros where the data should be.
    let path = run.picture(last).0;
    let length = fs::metadata(&path).unwrap().len();
    fs::write(&path, vec![0; length as usize]).unwrap();
    b.crash(10);
    let after = b.only();
    assert_eq!(after.frames, before.frames - 1);
    assert!(after.captured_ms < before.captured_ms);
    assert_eq!(b.cover(&id).last().unwrap().1, Cover::Missing(Miss::Lost));
    assert!(b.rec.picture(&id, last).is_err());
}

#[test]
fn a_picture_that_does_not_match_its_digest_is_not_shown() {
    let mut b = Bench::on();
    b.capture(10);
    b.save(15).unwrap();
    let id = b.only().id;
    let play = b.rec.playback(&id, b.now).unwrap();
    let digest = play.frames[0].shot.clone().unwrap().digest;
    assert_eq!(digest, super::digest(&[7; PICTURE]));
    // Sealed the right way for its place, as a program of the same user could, and of the same size.
    let (path, context) = b.rec.runs[0].picture(1);
    fs::write(path, (LABELLED.close)(&[8; PICTURE], &context).unwrap()).unwrap();
    assert!(b.rec.picture(&id, 1).unwrap().open().is_err());
    assert!(b.rec.picture(&id, 2).unwrap().open().is_ok());
}

#[test]
fn where_footage_is_from_has_the_same_name_for_the_same_screen() {
    let mut b = Bench::new(LIMIT_BYTES);
    let capture = |b: &mut Bench, source: &str| {
        b.rec.start(surface(), source, b.now, b.wall).unwrap();
        b.capture(5);
        b.stop();
        b.rec.runs.last().unwrap().origin.clone().unwrap()
    };
    let first = capture(&mut b, "screen:a");
    let again = capture(&mut b, "screen:a");
    let other = capture(&mut b, "screen:b");
    b.restart();
    let later = capture(&mut b, "screen:a");
    assert_eq!(first.surface_id, again.surface_id);
    assert_eq!(first.surface_id, later.surface_id);
    assert_ne!(first.surface_id, other.surface_id);
    assert_eq!(first.boot_id, again.boot_id);
    assert_ne!(first.boot_id, later.boot_id);
    assert_eq!(first.device_id, later.device_id);
    let named = b.files().into_iter().any(|path| {
        let bytes = fs::read(path).unwrap();
        bytes.windows(8).any(|w| w == b"screen:a")
    });
    assert!(!named, "what was picked is not written down");
}

#[test]
fn health_adds_up_to_the_length() {
    let mut b = Bench::on();
    let seen = |visible, withheld, took| {
        let read_ms = b.now.total_ms + took;
        Grab::Frame {
            file: vec![7; PICTURE],
            width: 4,
            height: 3,
            seen: Seen {
                read_ms,
                visible,
                withheld,
            },
        }
    };
    let (covered, black) = (seen(Some(20), false, 40), seen(None, true, 250));
    b.tick(covered);
    b.tick(black);
    b.capture(30);
    b.pass(3_000);
    b.rec.pause(b.now);
    b.capture(MINUTE);
    b.rec.resume(b.now);
    b.capture(20);
    b.pass(1_000);
    b.live(40, || Grab::Miss(Miss::Locked));
    b.save(15).unwrap();
    let play = b.rec.playback(&b.only().id, b.now).unwrap();
    let (health, recording) = (play.health, play.recording);
    assert_eq!((health.covered, health.withheld), (1, 1));
    assert_eq!(health.slowest_ms, 250);
    assert_eq!((health.paused_ms, health.longest_gap_ms), (60_000, 60_000));
    assert_eq!(
        recording.captured_ms + health.paused_ms + health.edge_ms + health.missing_ms,
        recording.length_ms
    );
}

#[test]
fn sessions_that_go_within_a_day_are_announced() {
    let mut b = Bench::on();
    b.work("a");
    b.capture(MINUTE);
    b.save(15).unwrap();
    assert_eq!(b.rec.expiring(b.now, b.wall), None, "still going on");
    b.stop();
    b.pass(5 * 24 * 3_600_000);
    assert_eq!(b.rec.expiring(b.now, b.wall), None);
    b.pass(24 * 3_600_000);
    let soon = b.rec.expiring(b.now, b.wall).unwrap();
    assert_eq!(soon.count, 1, "not the clip, which stays");
    let session = b.list().into_iter().find(|r| r.expires_at.is_some());
    let session = session.unwrap();
    assert_eq!(Some(soon.next_at), session.expires_at);
    b.rec.set_forever(&session.id, true).unwrap();
    assert_eq!(b.rec.expiring(b.now, b.wall), None);
}

#[test]
fn saving_while_capture_is_off_gives_what_was_captured_or_says_it_was_off() {
    let mut b = Bench::on();
    b.capture(3 * MINUTE);
    b.stop();
    b.capture(5 * MINUTE);
    assert_eq!(b.save(15).unwrap(), 180_000);
    let clip = b.only();
    let last = clip.started_at.unwrap() + clip.length_ms as i64;
    assert_eq!(last, b.wall - 300_000, "nothing from the time it was off");
    b.capture(20 * MINUTE);
    let problem = b.save(15).unwrap_err();
    assert!(problem.contains("Capture was off"), "{problem}");
    assert_eq!(b.list().len(), 1);
}

#[test]
fn footage_from_before_there_were_digests_can_still_be_read() {
    let mut b = Bench::new(LIMIT_BYTES);
    let id = "20270115-080000";
    let dir = b.root.join(FOOTAGE).join(id);
    fs::create_dir_all(&dir).unwrap();
    let began = b.wall - 60_000;
    let lines = [
        format!(
            r#"{{"event":"open","t":0,"version":1,"started_at":{began},"surface":{{"kind":"screen","name":"Screen 1","app":null}}}}"#
        ),
        r#"{"event":"frame","t":0,"n":1,"width":4,"height":3,"bytes":BYTES}"#.to_string(),
        r#"{"event":"frame","t":10000,"n":2,"width":4,"height":3,"bytes":BYTES}"#.to_string(),
    ];
    let mut log = Vec::new();
    let sealed = |n: u32| (LABELLED.close)(&[7; 50], &format!("{id}/{n}.pic")).unwrap();
    for (i, line) in lines.iter().enumerate() {
        let line = line.replace("BYTES", &sealed(1).len().to_string());
        let line = (LABELLED.close)(line.as_bytes(), &format!("{id}/1.log/{i}")).unwrap();
        log.extend((line.len() as u32).to_le_bytes());
        log.extend(line);
    }
    fs::write(dir.join("000001.log"), log).unwrap();
    for n in 1..=2 {
        fs::write(dir.join(format!("{n:06}.pic")), sealed(n)).unwrap();
    }
    b.restart();
    assert_eq!(b.save(15).unwrap(), 10_000);
    let clip = b.only();
    assert_eq!(clip.started_at, Some(began));
    let play = b.rec.playback(&clip.id, b.now).unwrap();
    assert!(play.source.is_none() && play.frames[0].shot.is_none());
    assert_eq!(b.rec.picture(&clip.id, 2).unwrap().open().unwrap(), [7; 50]);
    let json = serde_json::to_value(&play.frames[0]).unwrap();
    assert_eq!(json, serde_json::json!({"n": 1, "t_ms": 0}));
}

/// What the logs on the disk name, and whether each of those pictures is there
fn logged_pictures(b: &Bench) -> Vec<bool> {
    let runs = b.rec.runs.iter();
    runs.flat_map(|run| {
        let logs = run.segments.iter().map(|s| run.read(s.seq, LABELLED));
        let entries: Vec<Entry> = logs.flat_map(|s| s.entries).collect();
        let named = entries.into_iter().filter_map(|entry| match entry {
            Entry::Frame { n, .. } => Some(run.picture(n).0.is_file()),
            // Read back as lost: it was named, and its file is not there.
            Entry::Miss {
                reason: Miss::Lost, ..
            } => Some(false),
            _ => None,
        });
        named.collect::<Vec<_>>()
    })
    .collect()
}

#[test]
fn nothing_waits_for_a_disk_that_answers_nothing_and_quitting_waits_only_so_long() {
    let mut b = Bench::on();
    b.house();
    let disk = b.rec.disk();
    let writer = disk.clone();
    let writer = std::thread::spawn(move || writer.serve());
    let stalled = disk.stall();
    let began = std::time::Instant::now();
    assert!(b.rec.hold(true, b.now, b.wall).is_ok());
    for _ in 0..3 {
        b.pass(10_000);
        b.take(frame());
    }
    b.rec.save(60_000, b.now, b.wall).unwrap();
    b.rec.pause(b.now);
    assert!(b.rec.active(b.now).unwrap().paused);
    b.rec.resume(b.now);
    b.rec.stop(End::AppQuit, b.now);
    b.rec.discard();
    assert!(began.elapsed() < Duration::from_secs(2), "{began:?}");
    assert!(!disk.finish(Duration::from_millis(100)));
    let folder = b.root.join(FOOTAGE);
    let written = |folder: &Path| -> Vec<PathBuf> {
        let runs = children(folder).into_iter();
        runs.flat_map(|(_, run)| children(&run))
            .map(|(_, path)| path)
            .filter(|path| path.extension().is_some_and(|e| e == "pic"))
            .collect()
    };
    assert!(written(&folder).is_empty(), "nothing got there yet");

    drop(stalled);
    assert!(disk.finish(Duration::from_secs(30)));
    disk.close();
    writer.join().unwrap();
    // What was kept is there with its pictures.
    assert_eq!(written(&folder).len(), 3);
    assert_eq!(logged_pictures(&b), [true; 3]);
    b.restart();
    assert_eq!(b.list().len(), 2);
    assert!(b.list().iter().all(|kept| kept.end != Some(End::Damaged)));
}

#[test]
fn a_picture_the_disk_has_no_time_for_is_a_gap_and_not_captured_time() {
    let mut b = Bench::on();
    let taken = QUEUED_PICTURES + 3;
    for _ in 0..taken {
        b.take(frame());
        b.pass(10_000);
    }
    assert!(b.rec.active(b.now).is_some(), "capture goes on");
    assert_eq!(b.missing(), Some(Miss::Lost));
    assert_eq!(b.pictures(), QUEUED_PICTURES);
    // The disk caught up.
    b.tick(frame());
    assert_eq!(b.missing(), None);
    b.save(15).unwrap();
    let clip = b.only();
    let queued = QUEUED_PICTURES as u64;
    assert_eq!(clip.captured_ms, (queued - 1) * 10_000);
    assert_eq!(
        b.cover(&clip.id),
        [
            ((queued - 1) * 10, Cover::Captured),
            (40, Cover::Missing(Miss::Lost))
        ]
    );
    assert_eq!(b.rec.used(), b.footage_bytes());
    b.restart();
    assert_eq!(b.only().captured_ms, clip.captured_ms);
}

#[test]
fn a_picture_still_on_its_way_does_not_count_until_it_is_on_the_disk() {
    let mut b = Bench::on();
    b.capture(30);
    b.save(15).unwrap();
    b.house();
    let id = b.only().id;
    let (buffered, frames) = (b.buffered_secs(), b.only().frames);
    for _ in 0..3 {
        b.pass(10_000);
        b.take(frame());
    }
    let clips = b.rec.save(60_000, b.now, b.wall).unwrap();
    assert_eq!(b.buffered_secs(), buffered);
    assert_eq!(
        b.rec.playback(&id, b.now).unwrap().frames.len() as u32,
        frames
    );
    let early = b.rec.captured_in(&clips, b.now);
    b.house();
    assert!(b.buffered_secs() >= buffered + 20);
    assert!(b.rec.captured_in(&clips, b.now) >= early + 20_000);
}

#[test]
fn what_the_writer_had_not_got_to_at_a_crash_is_not_claimed() {
    let mut b = Bench::on();
    b.capture(30);
    b.save(15).unwrap();
    b.house();
    let (pictures, before) = (b.pictures(), b.only().captured_ms);
    for _ in 0..3 {
        b.pass(10_000);
        b.take(frame());
    }
    b.forget_and_start_again();
    assert_eq!(b.pictures(), pictures);
    assert_eq!(b.only().captured_ms, before);
    assert!(logged_pictures(&b).iter().all(|there| *there));
}

#[test]
fn a_picture_that_cannot_be_written_ends_capture_and_is_never_logged() {
    let mut b = Bench::on();
    b.capture(30);
    b.save(15).unwrap();
    b.house();
    let before = b.only().captured_ms;
    let frames = b.rec.active(b.now).unwrap().frames;
    // A folder where the next picture belongs
    let (path, _) = b.rec.runs[0].picture(frames + 1);
    fs::create_dir(&path).unwrap();
    b.pass(10_000);
    b.take(frame());
    b.pass(10_000);
    // Taken before anyone knew. It is written all the same, and it is real.
    b.take(frame());
    b.house();
    assert!(b.rec.active(b.now).is_none());
    assert_eq!(b.rec.ended(), Some(End::WriteFailed));
    fs::remove_dir(&path).unwrap();
    // The line that says it is lost is a little shorter than the one that was counted for it.
    assert!((b.footage_bytes()..b.footage_bytes() + 1_000).contains(&b.rec.used()));
    b.save(15).unwrap();
    let cover = b.cover(&b.list()[0].id);
    assert!(
        cover.contains(&(20, Cover::Missing(Miss::Lost))),
        "{cover:?}"
    );
    assert!(b.list().iter().all(|kept| kept.captured_ms == before));
    b.restart();
    assert!(b.list().iter().all(|kept| kept.captured_ms == before));
    assert!(b.rec.picture(&b.list()[0].id, frames + 1).is_err());
}

#[test]
fn a_log_that_cannot_be_added_to_ends_capture_and_leaves_no_picture_behind() {
    let mut b = Bench::on();
    b.capture(30);
    let pictures = b.pictures();
    let log = b.rec.runs[0].log_path(1);
    let written = fs::read(&log).unwrap();
    fs::remove_file(&log).unwrap();
    fs::create_dir(&log).unwrap();
    b.pass(10_000);
    b.take(frame());
    b.pass(10_000);
    b.take(frame());
    b.house();
    assert_eq!(b.rec.ended(), Some(End::WriteFailed));
    assert_eq!(b.pictures(), pictures);
    fs::remove_dir(&log).unwrap();
    fs::write(&log, written).unwrap();
    b.restart();
    assert!(logged_pictures(&b).iter().all(|there| *there));
}

#[test]
fn what_is_deleted_stays_deleted_whatever_was_still_queued() {
    let mut b = Bench::on();
    b.capture(30);
    b.save(15).unwrap();
    for _ in 0..3 {
        b.pass(10_000);
        b.take(frame());
    }
    b.rec.delete(&b.only().id).unwrap();
    b.rec.discard();
    b.house();
    assert_eq!((b.pictures(), b.rec.used()), (0, 0));
    assert!(b.list().is_empty());
    assert!(children(&b.root.join("kept")).is_empty());
}

#[test]
fn a_change_to_what_is_kept_is_written_after_the_ones_before_it() {
    let mut b = Bench::on();
    b.capture(30);
    assert!(b.work("project"));
    b.rec.work("other", b.wall, b.now, b.wall);
    b.rec.work("third", b.wall, b.now, b.wall);
    b.house();
    assert_eq!(children(&b.root.join("kept")).len(), 1);
    b.restart();
    assert_eq!(b.only().projects, ["other", "project", "third"]);
}

/// A folder where the file of the one kept thing belongs, so that nothing can take its place
fn block_kept(b: &Bench) -> PathBuf {
    let file = children(&b.root.join("kept")).pop().unwrap().1;
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    file
}

#[test]
fn a_kept_file_that_cannot_be_written_ends_capture_and_is_tried_again() {
    let mut b = Bench::on();
    b.capture(30);
    assert!(b.work("project"));
    let file = block_kept(&b);
    let from = b.rec.disk.mark();
    b.rec.work("other", b.wall, b.now, b.wall);
    let to = b.rec.disk.mark();
    b.house();
    assert!(!b.rec.disk.wait(from, to));
    assert_eq!(b.rec.ended(), Some(End::WriteFailed));
    assert!(b.rec.disk.is_busy(), "the house keeps coming back to it");
    fs::remove_dir(&file).unwrap();
    b.house();
    assert!(!b.rec.disk.is_busy());
    b.restart();
    assert_eq!(b.only().projects, ["other", "project"]);
}

#[test]
fn a_write_that_is_tried_again_does_not_bring_back_what_was_deleted() {
    let mut b = Bench::on();
    b.capture(30);
    assert!(b.work("project"));
    let file = block_kept(&b);
    b.rec.work("other", b.wall, b.now, b.wall);
    b.rec.disk.run_pending();
    b.rec.delete(&b.only().id).unwrap();
    fs::remove_dir(&file).unwrap();
    b.house();
    assert!(children(&b.root.join("kept")).is_empty());
}

#[cfg(windows)]
#[test]
fn a_deletion_that_fails_still_counts_towards_the_limit_and_is_tried_again() {
    use std::os::windows::fs::OpenOptionsExt;

    let mut b = Bench::on();
    b.capture(30);
    b.save(15).unwrap();
    b.stop();
    let (path, _) = b.rec.runs[0].picture(1);
    // Nobody else may touch it while this is open.
    let held = File::options()
        .read(true)
        .share_mode(0)
        .open(&path)
        .unwrap();
    let from = b.rec.disk.mark();
    b.rec.delete(&b.only().id).unwrap();
    let to = b.rec.disk.mark();
    b.rec.disk.run_pending();
    assert!(!b.rec.disk.wait(from, to));
    assert!(b.rec.disk.stuck_bytes() >= PICTURE as u64);
    drop(held);
    b.house();
    assert_eq!((b.rec.disk.stuck_bytes(), b.pictures()), (0, 0));
}

#[test]
fn what_was_written_stays_due_until_it_is_forced_to_the_disk() {
    let mut b = Bench::on();
    b.take(frame());
    b.rec.disk.run_pending();
    assert!(b.rec.disk.is_busy());
    assert!(b.rec.disk.sync());
    assert!(!b.rec.disk.is_busy());
}

#[test]
fn a_disk_that_takes_nothing_ends_capture_with_a_reason() {
    let mut b = Bench::new(LIMIT_BYTES);
    fs::create_dir_all(&b.root).unwrap();
    // A file where the folder of the footage belongs
    fs::write(b.root.join(FOOTAGE), b"").unwrap();
    b.start();
    b.tick(frame());
    assert!(b.rec.active(b.now).is_none());
    assert_eq!(b.rec.ended(), Some(End::WriteFailed));
    assert_eq!(b.rec.buffered_ms(b.now), 0);
    assert!(b.save(15).is_err());
}

#[test]
fn a_failure_that_came_in_after_capture_ended_does_not_end_the_next_one() {
    let mut b = Bench::on();
    b.capture(30);
    let next = b.rec.active(b.now).unwrap().frames + 1;
    let (path, _) = b.rec.runs[0].picture(next);
    fs::create_dir(&path).unwrap();
    b.pass(10_000);
    b.take(frame());
    b.rec.stop(End::User, b.now);
    // Nobody has heard of the failure yet.
    b.rec.disk.run_pending();
    b.pass(10_000);
    b.start();
    b.tick(frame());
    assert!(b.rec.active(b.now).is_some());
    assert_eq!(b.rec.ended(), None);
    fs::remove_dir(&path).unwrap();
}

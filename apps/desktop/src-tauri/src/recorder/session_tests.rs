use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

struct Bench {
    rec: Recorder,
    now: Clock,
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
        jpeg: vec![7; 100],
        width: 4,
        height: 3,
    }
}

impl Bench {
    fn new(limit: u64) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "parallax-recorder-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        Self {
            rec: Recorder::new(root.clone(), limit),
            now: Clock {
                total_ms: 5_000_000,
                awake_ms: 1_000_000,
            },
            root,
        }
    }

    fn started() -> (Self, String) {
        let mut bench = Self::new(LIMIT_BYTES);
        let id = bench.start();
        (bench, id)
    }

    fn start(&mut self) -> String {
        self.rec
            .start(surface(), self.now, 1_800_000_000_000)
            .unwrap()
    }

    fn wait(&mut self, secs: u64) {
        self.now.total_ms += secs * 1000;
        self.now.awake_ms += secs * 1000;
    }

    fn sleep(&mut self, secs: u64) {
        self.now.total_ms += secs * 1000;
    }

    fn tick(&mut self, grab: Grab) {
        if let Some(tick) = self.rec.begin_tick(self.now) {
            let saved = tick.save(&grab);
            self.rec.end_tick(tick, grab, saved);
        }
    }

    /// `n` frames, ten seconds apart, the first one now.
    fn frames(&mut self, n: u32) {
        for i in 0..n {
            if i > 0 {
                self.wait(10);
            }
            self.tick(frame());
        }
    }

    fn stop(&mut self) {
        self.rec.stop(End::User, self.now);
    }

    fn active(&self) -> Active {
        self.rec.active(self.now).unwrap()
    }

    /// (seconds, what the stretch holds)
    fn cover(&self, id: &str) -> Vec<(u64, Cover)> {
        let play = self.rec.playback(id).unwrap();
        play.segments
            .iter()
            .map(|s| ((s.to_ms - s.from_ms) / 1000, s.cover))
            .collect()
    }

    fn recording(&self, id: &str) -> Recording {
        self.rec.playback(id).unwrap().recording
    }
}

#[test]
fn nothing_is_written_until_a_recording_is_started() {
    let mut b = Bench::new(LIMIT_BYTES);
    b.tick(frame());
    assert!(b.rec.active(b.now).is_none());
    assert!(!b.root.exists());
    assert!(b.rec.list().unwrap().is_empty());
}

#[test]
fn a_five_second_recording_keeps_its_one_frame_and_claims_no_time() {
    let (mut b, id) = Bench::started();
    b.tick(frame());
    b.wait(5);
    b.stop();

    let recording = b.recording(&id);
    assert_eq!((recording.frames, recording.end), (1, End::User));
    assert_eq!((recording.length_ms, recording.captured_ms), (5_000, 0));
    assert_eq!(b.cover(&id), [(5, Cover::Edge)]);
    let file = b.rec.frame_file(&id, 1).unwrap();
    assert_eq!(fs::read(file).unwrap(), [7; 100]);
}

#[test]
fn frames_are_due_every_ten_seconds_without_drifting() {
    let (mut b, id) = Bench::started();
    assert_eq!(b.rec.next_frame(&id, b.now), Some(Some(0)));
    b.now.total_ms += 300;
    b.now.awake_ms += 300;
    b.tick(frame());
    assert_eq!(b.rec.next_frame(&id, b.now), Some(Some(9_700)));
    b.rec.pause(PausedBy::User, b.now);
    assert_eq!(b.rec.next_frame(&id, b.now), Some(None));
    b.stop();
    assert_eq!(b.rec.next_frame(&id, b.now), None);
}

#[test]
fn a_pause_is_not_captured_time_and_the_timer_agrees_with_the_log() {
    let (mut b, id) = Bench::started();
    b.frames(4);
    b.wait(4);
    b.rec.pause(PausedBy::User, b.now);
    b.wait(60);
    b.tick(frame());
    b.rec.resume(b.now);
    b.frames(3);
    let live = b.active().captured_ms;
    b.stop();

    assert_eq!(
        b.cover(&id),
        [
            (30, Cover::Captured),
            (4, Cover::Edge),
            (60, Cover::Paused),
            (20, Cover::Captured)
        ]
    );
    let recording = b.recording(&id);
    assert_eq!(recording.frames, 7);
    assert_eq!((live, recording.captured_ms), (50_000, 50_000));
}

#[test]
fn a_picture_taken_before_a_pause_or_stop_is_thrown_away() {
    let pause = |b: &mut Bench| b.rec.pause(PausedBy::User, b.now);
    let pause_and_resume = |b: &mut Bench| {
        b.rec.pause(PausedBy::User, b.now);
        b.rec.resume(b.now);
    };
    for change in [pause, pause_and_resume, Bench::stop] {
        let (mut b, id) = Bench::started();
        let tick = b.rec.begin_tick(b.now).unwrap();
        let picture = frame();
        // Also when it is on the disk by then.
        let saved = tick.save(&picture);
        assert!(b.rec.wants(&tick));
        change(&mut b);
        assert!(!b.rec.wants(&tick));
        b.rec.end_tick(tick, picture, saved);
        b.stop();

        assert_eq!(b.recording(&id).frames, 0);
        let files = fs::read_dir(b.root.join(&id)).unwrap().count();
        assert_eq!(files, 1, "only the log is left");
    }
}

#[test]
fn a_picture_that_took_too_long_is_not_kept() {
    let (mut b, id) = Bench::started();
    let tick = b.rec.begin_tick(b.now).unwrap();
    b.wait(10);
    assert!(matches!(tick.in_time(frame(), b.now), Grab::Frame { .. }));
    b.wait(1);
    let late = tick.in_time(frame(), b.now);
    let saved = tick.save(&late);
    b.rec.end_tick(tick, late, saved);
    assert_eq!(b.active().missing, Some(Miss::Stalled));
    b.stop();
    assert_eq!(b.recording(&id).frames, 0);
}

#[test]
fn a_picture_that_cannot_be_saved_ends_the_recording() {
    let (mut b, id) = Bench::started();
    b.frames(2);
    b.wait(10);
    let tick = b.rec.begin_tick(b.now).unwrap();
    let full = io::Error::from(io::ErrorKind::StorageFull);
    b.rec.end_tick(tick, frame(), Err(full));
    assert_eq!(b.rec.ended().unwrap().reason, End::WriteFailed);
    assert_eq!(b.recording(&id).frames, 2);
}

#[test]
fn a_short_sleep_is_a_gap_and_recording_carries_on() {
    let (mut b, id) = Bench::started();
    b.frames(2);
    b.wait(3);
    b.sleep(120);
    b.wait(7);
    b.frames(2);
    b.stop();
    assert_eq!(
        b.cover(&id),
        [
            (10, Cover::Captured),
            (130, Cover::Missing(Miss::Asleep)),
            (10, Cover::Captured)
        ]
    );
}

#[test]
fn a_long_sleep_leaves_the_recording_paused() {
    let (mut b, id) = Bench::started();
    b.frames(2);
    b.sleep(8 * 3600);
    b.tick(frame());
    assert_eq!(b.active().paused_by, Some(PausedBy::Auto));
    b.wait(30);
    b.tick(frame());
    b.stop();
    assert_eq!(b.recording(&id).frames, 2);
    assert_eq!(b.cover(&id)[1].1, Cover::Missing(Miss::Asleep));
}

#[test]
fn a_lock_is_named_and_pauses_the_recording_after_ten_minutes() {
    let (mut b, id) = Bench::started();
    b.frames(1);
    for _ in 0..59 {
        b.wait(10);
        b.tick(Grab::Miss(Miss::Locked));
        assert_eq!(b.active().missing, Some(Miss::Locked));
        assert_eq!(b.active().paused_by, None);
    }
    b.wait(10);
    b.tick(Grab::Miss(Miss::Locked));
    assert_eq!(b.active().paused_by, Some(PausedBy::Auto));

    b.rec.resume(b.now);
    b.frames(2);
    assert_eq!(b.active().missing, None);
    b.stop();
    assert_eq!(
        b.cover(&id),
        [(600, Cover::Missing(Miss::Locked)), (10, Cover::Captured)]
    );
}

#[test]
fn a_late_frame_does_not_vouch_for_the_time_before_it() {
    let (mut b, id) = Bench::started();
    b.frames(1);
    b.wait(40);
    b.frames(1);
    b.stop();
    assert_eq!(b.cover(&id), [(40, Cover::Missing(Miss::Stalled))]);
    assert_eq!(b.recording(&id).captured_ms, 0);
}

#[test]
fn a_closed_window_ends_the_recording_and_says_so_until_dismissed() {
    let (mut b, _) = Bench::started();
    b.frames(2);
    b.wait(10);
    b.tick(Grab::Gone);
    assert!(b.rec.active(b.now).is_none());
    let ended = b.rec.ended().unwrap();
    assert_eq!((ended.reason, ended.frames), (End::WindowClosed, 2));
    assert_eq!(b.rec.list().unwrap()[0].end, End::WindowClosed);
    b.rec.dismiss();
    assert!(b.rec.ended().is_none());
}

#[test]
fn the_storage_limit_stops_recording_and_deletes_nothing() {
    let mut b = Bench::new(700);
    let id = b.start();
    b.frames(10);
    assert!(b.rec.active(b.now).is_none());
    assert_eq!(b.rec.ended().unwrap().reason, End::StorageFull);
    let recording = b.recording(&id);
    assert!(recording.frames > 0);
    assert_eq!(recording.end, End::StorageFull);
    assert_eq!(b.rec.used(), recording.bytes);

    b.rec.limit = b.rec.used();
    assert!(b.rec.start(surface(), b.now, 0).is_err());
    b.rec.delete(&id).unwrap();
    assert_eq!(b.rec.used(), 0);
    b.start();
}

#[test]
fn a_crash_leaves_what_was_captured_and_no_more() {
    let (mut b, id) = Bench::started();
    b.frames(3);
    let log = b.root.join(&id).join(LOG);
    let mut file = OpenOptions::new().append(true).open(log).unwrap();
    file.write_all(b"{\"event\":\"frame\",\"t\":999").unwrap();
    let unlogged = b.root.join(&id).join(NEXT);
    fs::write(&unlogged, [7; 100]).unwrap();

    b.rec = Recorder::new(b.root.clone(), LIMIT_BYTES);
    assert!(b.rec.active(b.now).is_none(), "it must not resume itself");
    let recording = b.rec.list().unwrap().remove(0);
    assert_eq!(recording.end, End::Interrupted);
    assert_eq!((recording.frames, recording.captured_ms), (3, 20_000));
    assert_eq!(recording.length_ms, 20_000);
    assert!(!unlogged.exists());
    assert_eq!(b.rec.used(), recording.bytes);
}

#[test]
fn a_folder_without_a_readable_log_can_still_be_seen_and_deleted() {
    let mut b = Bench::new(LIMIT_BYTES);
    let dir = b.root.join("20261223-101010");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("000001.jpg"), [1; 50]).unwrap();
    b.rec = Recorder::new(b.root.clone(), LIMIT_BYTES);
    let recording = b.rec.list().unwrap().remove(0);
    assert_eq!((recording.end, recording.bytes), (End::Damaged, 50));
    b.rec.delete(&recording.id).unwrap();
    assert!(!dir.exists());
}

#[test]
fn ids_cannot_reach_outside_the_folder_or_into_a_running_recording() {
    let (mut b, id) = Bench::started();
    for bad in ["", "..", "../x", "a", "C:\\", "2026/12"] {
        assert!(b.rec.delete(bad).is_err());
        assert!(b.rec.frame_file(bad, 1).is_err());
    }
    assert!(b.rec.delete(&id).is_err());
    assert!(b.rec.start(surface(), b.now, 0).is_err());
    assert!(b.rec.list().unwrap().is_empty());
}

#[test]
fn two_recordings_in_one_second_get_their_own_folders() {
    let (mut b, first) = Bench::started();
    b.stop();
    let second = b.start();
    assert_ne!(first, second);
    assert!(valid_id(&second));
}

#[test]
fn the_page_reads_what_a_stretch_holds_as_one_word() {
    let words = |cover: Cover| serde_json::to_value(cover).unwrap();
    assert_eq!(words(Cover::Captured), "captured");
    assert_eq!(words(Cover::Missing(Miss::NotResponding)), "not_responding");
}

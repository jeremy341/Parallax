//! The guarantees of the recorder against a real X server, window manager, compositor, key store and buses. `run.sh`
//! sets all of that up in a container: two monitors, `LEFT` and `RIGHT`, of 800×900 each. Never run it on a desktop
//! somebody is using.

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use super::footage::{Miss, Surface, SurfaceKind, Why};
use super::platform::{self, Target};
use super::replay::{Grab, Recorder, LIMIT_BYTES};
use super::seal;

const GREEN: &str = "00c000";
const RED: &str = "e00000";
const BLUE: &str = "0000e0";

/// Every check by its name. `run.sh` runs each in a process of its own.
const CHECKS: &[(&str, fn())] = &[
    ("the_desktop_offers_both_screens_and_the_windows", the_desktop_offers_both_screens_and_the_windows),
    ("what_is_not_excluded_is_in_the_picture", what_is_not_excluded_is_in_the_picture),
    ("a_private_program_stops_pictures_of_its_screen_however_it_shows", a_private_program_stops_pictures_of_its_screen_however_it_shows),
    ("the_other_monitor_is_another_screen", the_other_monitor_is_another_screen),
    ("private_browser_windows_notifications_and_unnamed_windows_stop_pictures", private_browser_windows_notifications_and_unnamed_windows_stop_pictures),
    ("a_real_program_is_known_by_its_name", a_real_program_is_known_by_its_name),
    ("a_private_window_that_opens_while_a_picture_is_taken_is_never_in_it", a_private_window_that_opens_while_a_picture_is_taken_is_never_in_it),
    ("a_window_is_captured_alone", a_window_is_captured_alone),
    ("a_closed_window_is_gone_and_no_other_takes_its_place", a_closed_window_is_gone_and_no_other_takes_its_place),
    ("a_program_that_hangs_is_not_read_and_leaves_nothing_on_the_screen", a_program_that_hangs_is_not_read_and_leaves_nothing_on_the_screen),
    ("what_a_window_that_never_draws_holds_after_being_covered", what_a_window_that_never_draws_holds_after_being_covered),
    ("nothing_is_captured_while_locked_or_switched_away", nothing_is_captured_while_locked_or_switched_away),
    ("nothing_is_captured_without_a_session_bus", nothing_is_captured_without_a_session_bus),
    ("nothing_is_captured_under_wayland_or_without_a_server", nothing_is_captured_under_wayland_or_without_a_server),
    ("without_a_compositor_or_with_one_that_draws_itself", without_a_compositor_or_with_one_that_draws_itself),
    ("what_is_kept_is_sealed_and_opens_after_a_restart", what_is_kept_is_sealed_and_opens_after_a_restart),
    ("a_key_is_made_only_when_asked_for", a_key_is_made_only_when_asked_for),
    ("the_key_is_the_same_in_the_next_process", the_key_is_the_same_in_the_next_process),
    ("a_key_is_refused", a_key_is_refused),
];

pub fn main() {
    let wanted = std::env::args().nth(1);
    let Some((_, check)) = CHECKS
        .iter()
        .find(|(name, _)| Some(*name) == wanted.as_deref())
    else {
        for (name, _) in CHECKS {
            println!("{name}");
        }
        return;
    };
    check();
}

/// A window of a program of its own. Dropping it ends the program.
struct Win {
    child: Child,
    input: ChildStdin,
    id: u32,
}

impl Win {
    fn open(program: &str, args: &[&str]) -> Win {
        Self::open_on(program, args, None)
    }

    fn open_on(program: &str, args: &[&str], display: Option<&str>) -> Win {
        let apps = PathBuf::from("/tmp/apps");
        std::fs::create_dir_all(&apps).unwrap();
        let path = apps.join(program);
        if !path.exists() {
            let helper = std::env::var("WINDOW_BIN").expect("run.sh sets WINDOW_BIN");
            std::fs::copy(helper, &path).unwrap();
        }
        let mut command = Command::new(path);
        command.args(args).stdin(Stdio::piped()).stdout(Stdio::piped());
        if let Some(display) = display {
            command.env("DISPLAY", display);
        }
        let mut child = command.spawn().unwrap();
        let mut id = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut id)
            .unwrap();
        let input = child.stdin.take().unwrap();
        settle();
        Win {
            child,
            input,
            id: id.trim().parse().unwrap(),
        }
    }

    fn tell(&mut self, line: &str) {
        writeln!(self.input, "{line}").unwrap();
    }

    fn target(&self) -> Target {
        Target::Window {
            window: self.id,
            process: self.child.id(),
        }
    }

    fn signal(&self, signal: &str) {
        run("kill", &[signal, &self.child.id().to_string()]);
    }
}

impl Drop for Win {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        settle();
    }
}

fn settle() {
    sleep(Duration::from_millis(700));
}

fn run(program: &str, args: &[&str]) {
    let done = Command::new(program).args(args).status().unwrap();
    assert!(done.success(), "{program} {args:?}");
}

fn screen(name: &str) -> Target {
    Target::Screen {
        name: name.to_string(),
    }
}

fn excluded() -> Vec<String> {
    vec!["private-app".to_string()]
}

fn grab(target: &Target) -> Grab {
    platform::grab(target, &excluded())
}

fn what(grab: &Grab) -> String {
    match grab {
        Grab::Frame { width, height, .. } => format!("picture {width}x{height}"),
        Grab::Miss(reason) => format!("miss {reason:?}"),
        Grab::Private(app) => format!("private: {app}"),
        Grab::Gone => "gone".to_string(),
    }
}

/// How many pixels of a picture are about this colour.
fn count(grab: &Grab, colour: &str) -> usize {
    let Grab::Frame { file, .. } = grab else {
        panic!("no picture, but {}", what(grab));
    };
    let value = u32::from_str_radix(colour, 16).unwrap();
    let [_, r, g, b] = value.to_be_bytes();
    let near = |a: u8, b: u8| a.abs_diff(b) < 40;
    image::load_from_memory(file)
        .unwrap()
        .to_rgb8()
        .pixels()
        .filter(|p| near(p.0[0], r) && near(p.0[1], g) && near(p.0[2], b))
        .count()
}

fn is_private(grab: &Grab, app: &str) {
    assert!(
        matches!(grab, Grab::Private(name) if name == app),
        "{} instead of private: {app}",
        what(grab)
    );
}

fn the_desktop_offers_both_screens_and_the_windows() {
    assert_eq!(platform::limits(), (None, None));
    let work = Win::open("work-app", &[GREEN, "50", "50", "300", "200", "title=Work"]);
    let private = Win::open("private-app", &[RED, "400", "300", "200", "200", "title=Vault"]);
    let sources = platform::sources(&excluded());
    let names: Vec<_> = sources.iter().map(|(s, _)| s.name.as_str()).collect();
    assert!(names.contains(&"Screen 1 (LEFT)"), "{names:?}");
    assert!(names.contains(&"Screen 2 (RIGHT)"), "{names:?}");
    let of = |name: &str| &sources.iter().find(|(s, _)| s.name == name).unwrap().0;
    assert_eq!(of("Work").app.as_deref(), Some("work-app"));
    assert!(!of("Work").excluded);
    assert!(of("Vault").excluded);
    drop((work, private));
}

/// The control for everything below: without an exclusion the red window is in the picture.
fn what_is_not_excluded_is_in_the_picture() {
    let _work = Win::open("work-app", &[GREEN, "50", "50", "300", "200"]);
    let _other = Win::open("private-app", &[RED, "450", "300", "200", "200"]);
    let taken = platform::grab(&screen("LEFT"), &[]);
    assert!(count(&taken, GREEN) > 30_000, "{}", what(&taken));
    assert!(count(&taken, RED) > 30_000);
}

fn a_private_program_stops_pictures_of_its_screen_however_it_shows() {
    let _work = Win::open("work-app", &[GREEN, "50", "50", "300", "200"]);
    {
        let _private = Win::open("private-app", &[RED, "400", "300", "200", "200", "class=Vault"]);
        is_private(&grab(&screen("LEFT")), "private-app");
        // Half under another window
        let _over = Win::open("other-app", &[BLUE, "400", "300", "200", "100"]);
        is_private(&grab(&screen("LEFT")), "private-app");
        // All under it, where nothing of it shows
        let _all = Win::open("third-app", &[BLUE, "380", "260", "300", "300"]);
        is_private(&grab(&screen("LEFT")), "private-app");
    }
    {
        let _no_class = Win::open("private-app", &[RED, "400", "300", "200", "200"]);
        is_private(&grab(&screen("LEFT")), "private-app");
    }
    {
        let _no_frame = Win::open("private-app", &[RED, "400", "300", "200", "200", "no-wm"]);
        is_private(&grab(&screen("LEFT")), "private-app");
    }
    {
        let _by_class = Win::open("launcher", &[RED, "400", "300", "200", "200", "class=private-app"]);
        is_private(&grab(&screen("LEFT")), "private-app");
    }
    let free = grab(&screen("LEFT"));
    assert_eq!(count(&free, RED), 0);
    assert!(count(&free, GREEN) > 30_000);
}

fn the_other_monitor_is_another_screen() {
    let _work = Win::open("work-app", &[GREEN, "50", "50", "300", "200"]);
    {
        let _there = Win::open("private-app", &[RED, "1000", "300", "200", "200"]);
        let left = grab(&screen("LEFT"));
        assert_eq!(count(&left, RED), 0);
        assert!(count(&left, GREEN) > 30_000);
        is_private(&grab(&screen("RIGHT")), "private-app");
    }
    let _across = Win::open("private-app", &[RED, "700", "300", "200", "200", "no-wm"]);
    is_private(&grab(&screen("LEFT")), "private-app");
    is_private(&grab(&screen("RIGHT")), "private-app");
    assert!(matches!(grab(&screen("GONE")), Grab::Miss(Miss::ScreenMissing)));
}

fn private_browser_windows_notifications_and_unnamed_windows_stop_pictures() {
    {
        let title = "title=Page — Mozilla Firefox Private Browsing";
        let _private = Win::open("firefox-esr", &[RED, "400", "300", "200", "200", title]);
        is_private(&platform::grab(&screen("LEFT"), &[]), "A private window of firefox-esr");
    }
    {
        let _note = Win::open("some-app", &[RED, "400", "300", "200", "80", "type=notification", "no-wm"]);
        is_private(&platform::grab(&screen("LEFT"), &[]), "A notification");
    }
    {
        run("notify-send", &["-t", "4000", "A message", "from a private program"]);
        settle();
        is_private(&platform::grab(&screen("LEFT"), &[]), "A notification");
        run("dunstctl", &["close-all"]);
        settle();
    }
    // Over TCP the server does not know the process, and this window has no class.
    let tcp = std::env::var("TCP_DISPLAY").unwrap();
    let _unnamed = Win::open_on("remote-app", &[RED, "400", "300", "200", "200"], Some(&tcp));
    is_private(&platform::grab(&screen("LEFT"), &[]), "A window whose program cannot be told");
}

fn a_real_program_is_known_by_its_name() {
    let mut xterm = Command::new("xterm")
        .args(["-geometry", "40x10+400+300", "-bg", "red"])
        .spawn()
        .unwrap();
    sleep(Duration::from_secs(2));
    let taken = platform::grab(&screen("LEFT"), &["xterm".to_string()]);
    let _ = xterm.kill();
    let _ = xterm.wait();
    assert!(matches!(&taken, Grab::Private(app) if app.eq_ignore_ascii_case("xterm")), "{}", what(&taken));
}

fn a_private_window_that_opens_while_a_picture_is_taken_is_never_in_it() {
    let _work = Win::open("work-app", &[GREEN, "50", "50", "300", "200"]);
    // Sooner and later than the wait between the two looks
    for after_ms in [0, 100, 250, 400, 480, 500, 520, 600] {
        let mut private = Win::open("private-app", &[RED, "400", "300", "200", "200", "wait"]);
        let taking = std::thread::spawn(|| grab(&screen("LEFT")));
        sleep(Duration::from_millis(after_ms));
        private.tell("map");
        let taken = taking.join().unwrap();
        println!("opened after {after_ms} ms: {}", what(&taken));
        if let Grab::Frame { .. } = taken {
            assert_eq!(count(&taken, RED), 0, "after {after_ms} ms");
        }
    }
    let mut flashing = Win::open("private-app", &[RED, "400", "300", "200", "200", "wait"]);
    flashing.tell("flash");
    let mut pictures = 0;
    for _ in 0..30 {
        let taken = grab(&screen("LEFT"));
        if let Grab::Frame { .. } = taken {
            pictures += 1;
            assert_eq!(count(&taken, RED), 0);
        }
    }
    println!("{pictures} pictures of 30 while it came and went, none with it");
}

fn a_window_is_captured_alone() {
    let work = Win::open("work-app", &[GREEN, "100", "100", "300", "200", "title=Work"]);
    let taken = grab(&work.target());
    assert!(count(&taken, GREEN) >= 300 * 200 * 9 / 10, "{}", what(&taken));
    {
        let _over = Win::open("other-app", &[BLUE, "150", "150", "300", "200"]);
        let covered = grab(&work.target());
        assert_eq!(count(&covered, BLUE), 0, "only the window that was picked");
        assert!(count(&covered, GREEN) >= 300 * 200 * 9 / 10);
        assert!(matches!(&covered, Grab::Frame { seen, .. } if seen.visible < Some(100)));
    }
    {
        let _private = Win::open("private-app", &[RED, "150", "150", "100", "100"]);
        is_private(&grab(&work.target()), "private-app");
    }
    {
        let elsewhere = Win::open("private-app", &[RED, "500", "500", "100", "100"]);
        let apart = grab(&work.target());
        assert_eq!(count(&apart, RED), 0);
        is_private(&grab(&elsewhere.target()), "private-app");
    }
    run("xdotool", &["windowminimize", &work.id.to_string()]);
    settle();
    let minimized = grab(&work.target());
    assert!(matches!(minimized, Grab::Miss(Miss::Hidden)), "{}", what(&minimized));
}

fn a_closed_window_is_gone_and_no_other_takes_its_place() {
    let first = Win::open("work-app", &[GREEN, "100", "100", "300", "200", "title=Work"]);
    let target = first.target();
    drop(first);
    let _same_again = Win::open("work-app", &[GREEN, "100", "100", "300", "200", "title=Work"]);
    assert!(platform::is_gone(&target));
    assert!(matches!(grab(&target), Grab::Gone));
}

fn a_program_that_hangs_is_not_read_and_leaves_nothing_on_the_screen() {
    let work = Win::open("work-app", &[GREEN, "100", "100", "300", "200"]);
    work.signal("-STOP");
    let hung = grab(&work.target());
    assert!(matches!(hung, Grab::Miss(Miss::NotResponding)), "{}", what(&hung));
    {
        let _private = Win::open("private-app", &[RED, "150", "150", "100", "100"]);
    }
    let after = grab(&screen("LEFT"));
    assert_eq!(count(&after, RED), 0, "the compositor forgets what was closed");
    work.signal("-CONT");
}

/// A window gets what is on the screen where it grows, until it draws there. A program that draws nothing keeps it.
/// This says what happens in that case, which the app cannot rule out.
fn what_a_window_that_never_draws_holds_after_being_covered() {
    let mut blank = Win::open("work-app", &[GREEN, "100", "100", "200", "150", "no-background"]);
    {
        let _private = Win::open("private-app", &[RED, "200", "150", "300", "300", "no-wm"]);
        blank.tell("resize 400 300");
        settle();
        is_private(&grab(&blank.target()), "private-app");
    }
    let after = grab(&blank.target());
    match &after {
        Grab::Frame { .. } => println!("LEFTOVER: {} red pixels stayed", count(&after, RED)),
        other => println!("LEFTOVER: {}", what(other)),
    }
    // A program that draws its background, as they do, holds nothing.
    let mut drawn = Win::open("other-app", &[BLUE, "100", "500", "200", "150"]);
    {
        let _private = Win::open("private-app", &[RED, "200", "550", "300", "300", "no-wm"]);
        drawn.tell("resize 400 300");
        settle();
    }
    assert_eq!(count(&grab(&drawn.target()), RED), 0);
}

fn say(state: &str, value: &str) {
    std::fs::write(format!("/tmp/session/{state}"), value).unwrap();
    sleep(Duration::from_millis(200));
}

fn nothing_is_captured_while_locked_or_switched_away() {
    let work = Win::open("work-app", &[GREEN, "100", "100", "300", "200"]);
    let is_locked = || {
        for target in [screen("LEFT"), work.target()] {
            let taken = grab(&target);
            assert!(matches!(taken, Grab::Miss(Miss::Locked)), "{}", what(&taken));
        }
    };
    for (state, value) in [("LockedHint", "1"), ("Active", "0"), ("saver", "1"), ("saver_broken", "1"), ("logind_gone", "1")] {
        let before = platform::context(&work.target());
        say(state, value);
        println!("{state}={value}");
        is_locked();
        assert_ne!(platform::context(&work.target()), before);
        say(state, if state == "Active" { "1" } else { "0" });
        assert!(matches!(grab(&work.target()), Grab::Frame { .. }));
    }
    // A screen saver that says it cannot tell is not a locked screen.
    say("saver_unsupported", "1");
    assert!(matches!(grab(&work.target()), Grab::Frame { .. }));
    say("saver_unsupported", "0");
    // A locker that tells nobody, as i3lock does, is known by its hold on the keyboard.
    let mut locker = Command::new("i3lock").args(["-n", "-c", "000000"]).spawn().unwrap();
    sleep(Duration::from_secs(1));
    println!("i3lock");
    is_locked();
    let _ = locker.kill();
    let _ = locker.wait();
    settle();
    assert!(matches!(grab(&work.target()), Grab::Frame { .. }));
}

/// Without it no screen saver can be asked. The bus is connected to on first use, so this needs its own process.
fn nothing_is_captured_without_a_session_bus() {
    let work = Win::open("work-app", &[GREEN, "100", "100", "300", "200"]);
    std::env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent");
    for target in [screen("LEFT"), work.target()] {
        let taken = grab(&target);
        assert!(matches!(taken, Grab::Miss(Miss::Locked)), "{}", what(&taken));
    }
}

fn nothing_is_captured_under_wayland_or_without_a_server() {
    let _work = Win::open("work-app", &[GREEN, "100", "100", "300", "200"]);
    for (name, value) in [
        ("WAYLAND_DISPLAY", "wayland-0"),
        ("XDG_SESSION_TYPE", "wayland"),
        ("DISPLAY", ":77"),
    ] {
        let before = std::env::var_os(name);
        std::env::set_var(name, value);
        let (off, _) = platform::limits();
        let sources = platform::sources(&[]);
        let taken = grab(&screen("LEFT"));
        match before {
            Some(before) => std::env::set_var(name, before),
            None => std::env::remove_var(name),
        }
        println!("{name}={value}: {off:?}, {}", what(&taken));
        assert!(off.is_some() && sources.is_empty());
        assert!(matches!(taken, Grab::Miss(_)));
    }
}

fn without_a_compositor_or_with_one_that_draws_itself() {
    let work = Win::open("work-app", &[GREEN, "100", "100", "300", "200"]);
    run("pkill", &["-x", "picom"]);
    settle();
    let (off, _) = platform::limits();
    let taken = grab(&screen("LEFT"));
    assert!(off.is_some_and(|why| why.contains("compositing")));
    assert!(matches!(taken, Grab::Miss(_)), "{}", what(&taken));
    assert!(matches!(grab(&work.target()), Grab::Miss(_)));
    {
        // A stand-in for a desktop whose compositor draws things of its own.
        let _shell = Win::open("gnome-shell", &[BLUE, "0", "0", "1", "1", "compositor", "no-wm", "wait"]);
        let (off, screens) = platform::limits();
        assert!(off.is_none() && screens.is_some());
        let kinds: Vec<_> = platform::sources(&[]).iter().map(|(s, _)| s.kind).collect();
        assert!(!kinds.contains(&SurfaceKind::Screen) && kinds.contains(&SurfaceKind::Window));
        assert!(matches!(grab(&screen("LEFT")), Grab::Miss(_)));
        // It does not composite, so there is no picture of the window to read either.
        assert!(matches!(grab(&work.target()), Grab::Miss(_)));
    }
    Command::new("picom")
        .args(["--backend", "xrender", "-b"])
        .status()
        .unwrap();
    settle();
    assert_eq!(platform::limits(), (None, None));
}

/// The whole way of a picture with the real key store, and nothing readable on the disk.
fn what_is_kept_is_sealed_and_opens_after_a_restart() {
    seal::ready(true).unwrap();
    let _work = Win::open("work-app", &[GREEN, "100", "100", "300", "200"]);
    let folder = PathBuf::from("/tmp/footage-check");
    let _ = std::fs::remove_dir_all(&folder);
    let wall = || chrono::Utc::now().timestamp_millis();
    let new = || Recorder::new(folder.clone(), seal::OS, LIMIT_BYTES, 15 * 60_000);
    let mut rec = new();
    let surface = Surface {
        kind: SurfaceKind::Screen,
        name: "Screen 1".to_string(),
        app: None,
    };
    rec.start(surface, "screen:LEFT", platform::clock(), wall())
        .unwrap();
    for why in [Why::Start, Why::End] {
        rec.hurry(platform::clock(), why);
        let tick = rec.begin_tick(platform::clock(), wall()).unwrap();
        let taken = grab(&screen("LEFT"));
        assert!(matches!(taken, Grab::Frame { .. }), "{}", what(&taken));
        let saved = tick.save(&taken);
        rec.end_tick(tick, taken, saved);
        rec.disk().run_pending();
    }
    rec.save(15 * 60_000, platform::clock(), wall()).unwrap();
    rec.disk().run_pending();

    // As after a start of the app.
    let mut rec = new();
    rec.load(platform::clock(), wall());
    let list = rec.list(platform::clock());
    let play = rec.playback(&list[0].id, platform::clock()).unwrap();
    for frame in &play.frames {
        let picture = rec.picture(&list[0].id, frame.n).unwrap().open().unwrap();
        assert!(image::load_from_memory(&picture).is_ok());
    }
    assert_eq!(play.frames.len(), 2);
    let mut files = vec![folder.clone()];
    while let Some(path) = files.pop() {
        if path.is_dir() {
            files.extend(std::fs::read_dir(path).unwrap().map(|f| f.unwrap().path()));
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        for plain in [&b"\x89PNG"[..], b"\xff\xd8\xff", b"LEFT", b"captured"] {
            let found = bytes.windows(plain.len()).any(|part| part == plain);
            assert!(!found, "{plain:?} in {path:?}");
        }
    }
}

const SEALED: &str = "/tmp/sealed-check";

fn a_key_is_made_only_when_asked_for() {
    assert!(seal::ready(false).is_err());
    assert!((seal::OS.close)(b"a picture", "a").is_err());
    seal::ready(true).unwrap();
    std::fs::write(SEALED, (seal::OS.close)(b"a picture", "a").unwrap()).unwrap();
}

fn the_key_is_the_same_in_the_next_process() {
    seal::ready(false).unwrap();
    let sealed = std::fs::read(SEALED).unwrap();
    assert_eq!((seal::OS.open)(&sealed, "a").unwrap(), b"a picture");
}

/// With no key store, a locked keyring or one without a password, there is no key and so no recording. `WANT` is a
/// part of what is said.
fn a_key_is_refused() {
    let make = std::env::var("MAKE").is_ok();
    let why = seal::ready(make).unwrap_err();
    println!("{why}");
    assert!(why.contains(&std::env::var("WANT").unwrap()), "{why}");
    assert!((seal::OS.close)(b"a picture", "a").is_err());
}

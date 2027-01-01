use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use parallax_core::event::{App, Category, Class, Event, Kind};

use crate::browser::BrowserState;
use crate::classify::{agent_app, is_opencode_desktop, runs_children};
use crate::exclusions::Excluded;
use crate::platform::{self, Foreground};
use crate::reading_pref::ReadingPref;
use crate::tracking::Tracking;
use crate::watch::Watch;
use crate::window_kind;
use crate::{now, Msg};

const RECHECK: Duration = Duration::from_secs(15);
// An agent or a dev server started in the terminal or editor in front changes its class without changing the window,
// and OpenCode desktop changes project when another tab opens.
const RECHECK_HOST: Duration = Duration::from_secs(3);

#[allow(clippy::too_many_arguments)]
pub fn spawn(reports: Receiver<Option<Foreground>>, events: Sender<Msg>, watch: Sender<Watch>, browser: Arc<BrowserState>, excluded: Arc<Excluded>, tracking: Arc<Tracking>, reading: Arc<ReadingPref>, kinds: Arc<window_kind::Setting>) {
    thread::spawn(move || run(&reports, &events, &watch, &browser, &excluded, &tracking, &reading, &kinds));
}

#[allow(clippy::too_many_arguments)]
fn run(reports: &Receiver<Option<Foreground>>, events: &Sender<Msg>, watch: &Sender<Watch>, browser: &BrowserState, excluded: &Excluded, tracking: &Tracking, reading: &ReadingPref, kinds: &window_kind::Setting) {
    let mut current: Option<Foreground> = None;
    let mut last: Option<(Class, Option<String>, Option<App>)> = None;
    let mut document: Option<(u32, u64, String, String)> = None;
    let mut kind = None;
    // The browser in front while its category is wanted. It is looked at again more often than focus is: an extension's
    // report wakes nothing, and a Mac may not report a change of title. That must not move any other event.
    let mut browsing: Option<String> = None;
    // The program in front as the recorder was last told.
    let mut front = None;
    let mut recheck = RECHECK;
    let mut due = Instant::now() + recheck;
    let mut epoch = tracking.epoch();
    loop {
        let mut wait = due.saturating_duration_since(Instant::now());
        if browsing.is_some() {
            wait = wait.min(RECHECK_HOST);
        }
        let mut reported = false;
        match reports.recv_timeout(wait) {
            Ok(report) => {
                reported = true;
                current = report;
                while let Ok(newer) = reports.try_recv() {
                    current = newer;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let next_epoch = tracking.epoch();
        if !reported && next_epoch == epoch && Instant::now() < due {
            if let (Some(app), Some(fg)) = (&browsing, &current) {
                if tracking.active() && excluded.known() {
                    let next_kind = kinds.on().then(|| browser_category(app, fg, browser)).flatten();
                    if kind != next_kind {
                        if events.send(Msg::Window(next_kind)).is_err() {
                            return;
                        }
                        kind = next_kind;
                    }
                }
            }
            continue;
        }
        if next_epoch != epoch {
            (last, kind, front) = (None, None, None);
            document = None; // Send fresh focus even if the foreground application did not change.
            browser.clear();
            epoch = next_epoch;
        }
        if !tracking.active() || !excluded.known() {
            if front.take().is_some() && events.send(Msg::Program(None)).is_err() {
                return;
            }
            // Send fresh focus once collecting starts again.
            (last, document, kind, browsing) = (None, None, None, None);
            recheck = RECHECK_HOST;
            due = Instant::now() + recheck;
            continue;
        }
        recheck = RECHECK;
        let mut doc = None;
        let mut next_front = None;
        let mut next_kind = None;
        browsing = None;
        let state = match &current {
            None => (Class::Other, None, None),
            Some(fg) => {
                let excluded = excluded.current();
                let mut c = platform::classify(fg, &excluded);
                let app = (!c.excluded && !c.app.is_empty()).then(|| c.app.clone());
                if kinds.on() {
                    next_kind = if c.class == Class::BrowserUnknown {
                        browsing = Some(c.app.clone());
                        browser_category(&c.app, fg, browser)
                    } else {
                        window_kind::by_rule(&kinds.rules(), &c, &fg.wclass).or_else(|| window_kind::of(&c, &fg.wclass, "", browser))
                    };
                }
                if reading.enabled() && c.class == Class::Editor && fg.window != 0 {
                    let title = platform::editor_document_title(fg);
                    if fg.title.is_empty() && c.project.is_none() {
                        if let Some(title) = title.as_deref() {
                            let labeled = Foreground { title: title.to_string(), ..fg.clone() };
                            c.project = platform::classify(&labeled, &excluded).project;
                        }
                    }
                    if let Some(p) = c.project.as_ref() {
                        let inside = parallax_core::exclude::Exclusions { roots: vec![p.root.clone()] };
                        // Native title cannot distinguish an excluded file from a same-name work file.
                        if !excluded.covers(&p.root) && !excluded.roots.iter().any(|r| inside.covers(r)) {
                            if let Some(key) = title.as_deref().and_then(|title| title_document_key(&p.id, &fg.wclass, title)) {
                                doc = Some((fg.pid, fg.window, p.id.clone(), key));
                            }
                        }
                    }
                }
                if runs_children(&c.app, &fg.wclass) || is_opencode_desktop(&c.app, &fg.wclass) {
                    recheck = RECHECK_HOST;
                }
                if let Some(p) = &c.project {
                    if watch.send(Watch::Root(p.root.clone(), p.id.clone())).is_err() {
                        return;
                    }
                }
                let state = match (c.class, browser.current(&c.app)) {
                    (Class::BrowserUnknown, Some(tab)) => (tab.class, tab.project, None),
                    (Class::AgentApp, _) => (Class::AgentApp, c.project.map(|p| p.id), agent_app(&c.app, &fg.wclass)),
                    (class, _) => (class, c.project.map(|p| p.id), None),
                };
                next_front = app.map(|app| (app, state.1.clone()));
                state
            }
        };
        let stamp = now();
        if doc != document {
            let (project, key) = doc.as_ref().map_or((None, None), |(_, _, p, key)| (Some(p.clone()), Some(key.clone())));
            if events.send(Msg::Event(Event::new(stamp, project, Kind::EditorDocument { key }))).is_err() {
                return;
            }
            document = doc;
        }
        // Check a changed dashboard preference even if no backend event arrives.
        if reading.enabled() { recheck = recheck.min(RECHECK_HOST); }
        if last.as_ref() != Some(&state) {
            let e = Event::new(stamp, state.1.clone(), Kind::Focus { class: state.0, app: state.2 });
            if events.send(Msg::Event(e)).is_err() {
                return;
            }
            last = Some(state);
            // The recorder forgets the window's category at each focus.
            kind = None;
        }
        if kind != next_kind {
            if events.send(Msg::Window(next_kind)).is_err() {
                return;
            }
            kind = next_kind;
        }
        // Its own message: going between two programs of one class is no new focus.
        if front != next_front {
            if events.send(Msg::Program(next_front.clone())).is_err() {
                return;
            }
            front = next_front;
        }
        due = Instant::now() + recheck;
    }
}

// Only a browser's category comes from its title, which macOS has to be asked for.
fn browser_category(app: &str, fg: &Foreground, browser: &BrowserState) -> Option<Category> {
    let title = platform::editor_document_title(fg);
    window_kind::of_browser(app, title.as_deref().unwrap_or_default(), browser)
}

// Accept only a Markdown basename in the leading document slot, never a whole window title.
fn title_document_key(project: &str, window_class: &str, title: &str) -> Option<String> {
    // JetBrains window titles can end with the current file after a bracketed project path.
    let title = if window_class.to_ascii_lowercase().starts_with("jetbrains-") {
        title.rsplit_once("] – ").map_or(title, |(_, file)| file)
    } else { title };
    let name = title.split(" - ").next()?.split(" — ").next()?.split(" – ").next()?.trim()
        .trim_start_matches(['●', '•', '◉', '*']).trim();
    parallax_core::credit::markdown_document_key(project, name)
}

#[cfg(test)]
mod tests {
    use parallax_core::event::log_files;

    use super::*;
    use crate::platform::Backends;
    use crate::recorder::Recorder;
    use crate::status;

    /// The reader and the recorder together, against this test's own process: it is on no list, so only the window class
    /// says what is in front.
    #[test]
    fn categories_reach_the_log_and_a_secret_title_never_does() {
        let data = std::env::temp_dir().join(format!("parallax-focus-kinds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        let setting = Arc::new(window_kind::Setting::open(&data));
        setting.set(true).unwrap();
        let kept = crate::programs::Kept::open(&data);
        kept.setting.set(true).unwrap();
        let tracking = Arc::new(Tracking::open(data.clone()));
        let (reports, rx) = std::sync::mpsc::channel();
        let (events, msgs) = std::sync::mpsc::channel();
        let (watch, _watched) = std::sync::mpsc::channel();
        let recorder = {
            let (data, tracking, setting, kept) = (data.clone(), tracking.clone(), setting.clone(), kept.clone());
            thread::spawn(move || {
                let recorder = Recorder::open(&data, status::shared(), false, tracking).unwrap().note_windows(setting).keep_programs(kept);
                recorder.run(Backends::NONE, msgs).unwrap();
            })
        };
        spawn(rx, events.clone(), watch, Arc::default(), Arc::new(Excluded::new(data.clone())), tracking, Arc::default(), setting);
        let log = || -> String { log_files(&data).iter().map(|p| std::fs::read_to_string(p).unwrap_or_default()).collect() };
        let noted = || -> Vec<String> {
            log().lines()
                .filter_map(|l| serde_json::from_str::<Event>(l).ok())
                .filter_map(|e| match e.kind {
                    Kind::WindowKind { category } => Some(format!("{category:?}")),
                    Kind::Focus { .. } => Some("focus".into()),
                    _ => None,
                })
                .collect()
        };
        let front = |wclass: &str, title: &str| {
            let fg = Foreground { pid: std::process::id(), wclass: wclass.into(), title: title.into(), sessions: Vec::new(), window: 1 };
            reports.send(Some(fg)).unwrap();
        };
        let until = |want: &[&str]| {
            let end = Instant::now() + Duration::from_secs(30);
            while noted() != want {
                assert!(Instant::now() < end, "{:?}, not {want:?}", noted());
                thread::sleep(Duration::from_millis(50));
            }
        };

        front("discord", "#layoffs - Discord");
        until(&["focus", "Some(Chat)"]);
        // Another program of the same class: its category changes, with no new focus.
        front("vlc", "layoffs.mp4 - VLC");
        until(&["focus", "Some(Chat)", "Some(Video)"]);
        front("google-chrome", "Quarterly layoffs - Google Chrome");
        until(&["focus", "Some(Chat)", "Some(Video)", "focus"]);
        front("google-chrome", "Quarterly layoffs - YouTube - Google Chrome");
        until(&["focus", "Some(Chat)", "Some(Video)", "focus", "Some(Video)"]);
        // The window in front is this test's own program, under another class each time.
        events.send(Msg::PresenceReady).unwrap();
        thread::sleep(Duration::from_millis(1200));
        events.send(Msg::Quit).unwrap();
        recorder.join().unwrap();
        let day = chrono::Local::now().date_naive();
        let rows = kept.day(day);
        assert!(!rows.is_empty() && rows.iter().all(|r| r.program.to_lowercase().starts_with("parallax")), "{rows:?}");
        let text = log();
        for secret in ["layoffs", "Quarterly", "YouTube", "Google Chrome", "discord", "vlc"] {
            assert!(!text.contains(secret), "{secret} is in the log");
        }
        let _ = std::fs::remove_dir_all(data);
    }

    #[test]
    fn only_the_foreground_document_slot_can_supply_a_key() {
        assert_eq!(title_document_key("app", "code", "● Design.md — Editor"),
            parallax_core::credit::markdown_document_key("app", "Design.md"));
        assert!(title_document_key("app", "code", "app.rs - pinned.md - Editor").is_none());
        assert!(title_document_key("app", "code", "/private/notes.md").is_none());
        assert!(title_document_key("app", "code", "Editor (pinned: guide.md)").is_none());
        assert_eq!(title_document_key("app", "jetbrains-idea", "app [~/src/app] – Guide.md"),
            parallax_core::credit::markdown_document_key("app", "Guide.md"));
        assert!(title_document_key("app", "code", "app [~/src/app] – Guide.md").is_none());
    }
}

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use parallax_core::event::{App, Class, Event, Kind};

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
    let mut recheck = RECHECK;
    let mut epoch = tracking.epoch();
    loop {
        match reports.recv_timeout(recheck) {
            Ok(report) => {
                current = report;
                while let Ok(newer) = reports.try_recv() {
                    current = newer;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let next_epoch = tracking.epoch();
        if next_epoch != epoch {
            (last, kind) = (None, None);
            document = None; // Send fresh focus even if the foreground application did not change.
            browser.clear();
            epoch = next_epoch;
        }
        if !tracking.active() || !excluded.known() {
            // Send fresh focus once collecting starts again.
            (last, document, kind) = (None, None, None);
            recheck = RECHECK_HOST;
            continue;
        }
        recheck = RECHECK;
        let mut doc = None;
        let mut next_kind = None;
        let state = match &current {
            None => (Class::Other, None, None),
            Some(fg) => {
                let excluded = excluded.current();
                let mut c = platform::classify(fg, &excluded);
                if kinds.on() {
                    let browsing = c.class == Class::BrowserUnknown;
                    // Only a browser's category comes from its title, which macOS has to be asked for.
                    let title = browsing.then(|| platform::editor_document_title(fg)).flatten();
                    next_kind = window_kind::of(&c, &fg.wclass, title.as_deref().unwrap_or_default(), browser);
                    // The extension's report wakes nothing, and a Mac may not report a change of title.
                    if browsing {
                        recheck = RECHECK_HOST;
                    }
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
                match (c.class, browser.current(&c.app)) {
                    (Class::BrowserUnknown, Some(tab)) => (tab.class, tab.project, None),
                    (Class::AgentApp, _) => (Class::AgentApp, c.project.map(|p| p.id), agent_app(&c.app, &fg.wclass)),
                    (class, _) => (class, c.project.map(|p| p.id), None),
                }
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
    }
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
    use super::*;

    /// The reader against this test's own process, which is no program on any list: only the window class names it.
    #[test]
    fn a_focus_comes_before_its_category_and_a_title_is_never_passed_on() {
        let data = std::env::temp_dir().join(format!("parallax-focus-kinds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        let setting = Arc::new(window_kind::Setting::open(&data));
        let (reports, rx) = std::sync::mpsc::channel();
        let (events, msgs) = std::sync::mpsc::channel();
        let (watch, _watched) = std::sync::mpsc::channel();
        spawn(rx, events, watch, Arc::default(), Arc::new(Excluded::new(data.clone())), Arc::new(Tracking::open(data.clone())), Arc::default(), setting.clone());
        let secret = "Quarterly layoffs - YouTube - Google Chrome";
        let front = |wclass: &str| Some(Foreground { pid: std::process::id(), wclass: wclass.into(), title: secret.into(), sessions: Vec::new(), window: 1 });
        let next = || match msgs.recv_timeout(Duration::from_secs(20)).expect("a message") {
            Msg::Event(e) => {
                assert!(!serde_json::to_string(&e).unwrap().contains("layoffs"));
                e.kind.name().to_string()
            }
            Msg::Window(category) => format!("{category:?}"),
            _ => panic!("another message"),
        };

        reports.send(front("discord")).unwrap();
        assert_eq!(next(), "focus");
        assert!(msgs.recv_timeout(Duration::from_millis(300)).is_err(), "off: nothing is looked up");
        setting.set(true).unwrap();
        reports.send(front("discord")).unwrap();
        assert_eq!(next(), "Some(Chat)");
        // Another program of the same class: its category changes, with no new focus.
        reports.send(front("vlc")).unwrap();
        assert_eq!(next(), "Some(Video)");
        // A browser, by its window class on no list and so read by program: not one, and so no category.
        reports.send(front("nothing-known")).unwrap();
        assert_eq!(next(), "None");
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

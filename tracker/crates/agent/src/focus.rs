use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use parallax_core::event::{App, Class, Event, Kind};

use crate::browser::BrowserState;
use crate::classify::{agent_app, is_opencode_desktop, runs_children};
use crate::exclusions::Excluded;
use crate::platform::{self, Foreground};
use crate::tracking::Tracking;
use crate::watch::Watch;
use crate::{now, Msg};

const RECHECK: Duration = Duration::from_secs(15);
// An agent or a dev server started in the terminal or editor in front changes its class without changing the window,
// and OpenCode desktop changes project when another tab opens.
const RECHECK_HOST: Duration = Duration::from_secs(3);

pub fn spawn(reports: Receiver<Option<Foreground>>, events: Sender<Msg>, watch: Sender<Watch>, browser: Arc<BrowserState>, excluded: Arc<Excluded>, tracking: Arc<Tracking>) {
    thread::spawn(move || run(&reports, &events, &watch, &browser, &excluded, &tracking));
}

fn run(reports: &Receiver<Option<Foreground>>, events: &Sender<Msg>, watch: &Sender<Watch>, browser: &BrowserState, excluded: &Excluded, tracking: &Tracking) {
    let mut current: Option<Foreground> = None;
    let mut last: Option<(Class, Option<String>, Option<App>)> = None;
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
            last = None; // Send fresh focus even if the foreground application did not change.
            browser.clear();
            epoch = next_epoch;
        }
        if !tracking.active() {
            recheck = RECHECK_HOST;
            continue;
        }
        recheck = RECHECK;
        let state = match &current {
            None => (Class::Other, None, None),
            Some(fg) => {
                let c = platform::classify(fg, &excluded.current());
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
        if last.as_ref() != Some(&state) {
            let e = Event::new(now(), state.1.clone(), Kind::Focus { class: state.0, app: state.2 });
            if events.send(Msg::Event(e)).is_err() {
                return;
            }
            last = Some(state);
        }
    }
}

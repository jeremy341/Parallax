//! One end of the desktop app's end-to-end run (`apps/desktop/tests/e2e-proof.mjs`): connects this "computer" with the
//! device flow, then serves the local API with its proof calls on a data folder and port of its own. Nothing else of
//! parallaxd runs: no watching, no log reading, no tray.

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

use parallax_core::pairing::Pairing;

use crate::exclusions::Excluded;
use crate::sessions::Sessions;
use crate::shadow::Shadow;
use crate::{api, relay, status};

fn say(line: String) {
    println!("{line}");
    let _ = std::io::stdout().flush();
}

#[test]
#[ignore = "run by apps/desktop/tests/e2e-proof.mjs"]
fn serve_the_local_api_for_the_desktop_app() {
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"));
    let dir = PathBuf::from(var("PARALLAX_E2E_DIR"));
    let port: u16 = var("PARALLAX_E2E_PORT").parse().unwrap();
    assert_ne!(port, parallax_core::paths::API_PORT, "that is the port of the real tracker");

    let pairing = Pairing::begin(&var("PARALLAX_E2E_SERVER")).unwrap();
    say(format!("e2e code {}", pairing.user_code()));
    pairing.wait(&dir).unwrap();

    let (msgs, _heard) = mpsc::channel();
    let bound = Arc::new(AtomicBool::new(false));
    let waka = api::Wakatime {
        shadow: Arc::new(Shadow::new().unwrap()),
        sessions: Arc::new(Sessions::load(dir.join("sessions.json"))),
        bound: bound.clone(),
    };
    let relay = Some(Arc::new(relay::spawn(dir.clone())));
    let excluded = Arc::new(Excluded::new(dir.clone()));
    api::spawn(api::Ctx::new(port, dir, status::shared(), Arc::default(), excluded, msgs, relay, waka), port);
    while !bound.load(Ordering::Relaxed) {
        thread::sleep(Duration::from_millis(50));
    }
    say("e2e ready".to_string());
    // Until the script closes the input or ends this process.
    let _ = std::io::stdin().lock().lines().next();
}

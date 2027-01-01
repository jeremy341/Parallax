//! One picture for a snapshot, taken by the recorder's own rules: what it would black out or refuse (excluded apps,
//! private windows, a locked screen) a snapshot refuses too. Nothing is written here.

use std::panic::{catch_unwind, AssertUnwindSafe};

use tauri::{AppHandle, Manager};

use super::footage::{Miss, SurfaceKind};
use super::replay::Grab;
use super::{lock, platform, Shared, Source, GRAB_LIMIT};

/// Which screen or window to take.
pub(crate) enum Wanted<'a> {
    Id(&'a str),
    /// The window in front, as Windows says.
    Front,
    MainScreen,
}

pub(crate) struct Picture {
    /// A PNG or a JPEG file
    pub file: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// `screen` or `window`
    pub kind: &'static str,
    pub app: Option<String>,
}

fn pick<'a>(
    sources: &'a [(Source, platform::Target)],
    wanted: &Wanted,
) -> Option<&'a (Source, platform::Target)> {
    match wanted {
        Wanted::Id(id) => sources.iter().find(|(s, _)| s.id == *id),
        Wanted::MainScreen => sources
            .iter()
            .find(|(s, _)| s.kind == SurfaceKind::Screen && s.primary),
        Wanted::Front => {
            let front = platform::front()?;
            let prefix = format!("window:{front}:");
            sources.iter().find(|(s, _)| s.id.starts_with(&prefix))
        }
    }
}

/// Why a picture was not taken, in words.
fn missed(reason: Miss) -> &'static str {
    match reason {
        Miss::Locked => "Nothing is taken while the computer is locked.",
        Miss::Hidden => "That window is minimized or on another desktop.",
        Miss::Blocked => "That window does not allow being captured.",
        Miss::NotResponding | Miss::Stalled => {
            "That window is not answering, so no picture was taken."
        }
        Miss::ScreenMissing => "That screen is no longer there.",
        Miss::Blank => "The picture came out blank, so none was kept.",
        _ => "The picture could not be taken.",
    }
}

pub(crate) fn take(app: &AppHandle, wanted: Wanted) -> Result<Picture, String> {
    if let Some(why) = platform::limits().0 {
        return Err(why);
    }
    platform::permit()?;
    let shared = app.state::<Shared>();
    let excluded = lock(&shared.inner).settings.exclude_apps.clone();
    let sources = platform::sources(&excluded);
    let (source, target) = pick(&sources, &wanted).ok_or_else(|| match wanted {
        Wanted::Front => {
            "There is no other window in front to take. Open what you want to keep first."
                .to_string()
        }
        _ => "That screen or window is no longer there. Pick again.".to_string(),
    })?;
    if source.excluded {
        return Err(
            "That window is an excluded app or a private window, so it is not captured."
                .to_string(),
        );
    }
    let (of, without) = (target.clone(), excluded.clone());
    let grab = shared
        .grabber
        .take(GRAB_LIMIT, move || {
            catch_unwind(AssertUnwindSafe(|| platform::grab(&of, &without)))
                .unwrap_or(Grab::Miss(Miss::Failed))
        })
        .unwrap_or(Grab::Miss(Miss::Stalled));
    match grab {
        Grab::Frame {
            file,
            width,
            height,
            ..
        } => Ok(Picture {
            file,
            width,
            height,
            kind: match source.kind {
                SurfaceKind::Screen => "screen",
                SurfaceKind::Window => "window",
            },
            app: source.app.clone(),
        }),
        Grab::Private(_) => Err(
            "An excluded app or a private window is on the screen, so no picture was taken."
                .to_string(),
        ),
        Grab::Gone => Err("That window has closed.".to_string()),
        Grab::Miss(reason) => Err(missed(reason).to_string()),
    }
}

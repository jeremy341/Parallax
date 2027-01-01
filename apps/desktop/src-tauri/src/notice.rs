//! The Windows notification for new picture requests. The status poller calls `tick`, so it also works with every
//! window closed. It names the minutes asked for and the day to answer by, nothing about what was done in them.
//! Windows' own settings decide whether it shows. Other systems get none.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use chrono::{DateTime, TimeZone};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::{recorder, webviews};

const FILE: &str = "notices.json";
/// As often as the pages look, and sooner after a look that did not work.
const EVERY: Duration = Duration::from_secs(15 * 60);
const AGAIN: Duration = Duration::from_secs(60);
/// Where a click leads.
const PAGE: &str = "/recording#checks";

static NEXT: Mutex<Option<Instant>> = Mutex::new(None);
static LOOKING: AtomicBool = AtomicBool::new(false);
/// Held while the file is read and written back.
static STORE: Mutex<()> = Mutex::new(());

/// An open request, as far as a notification needs it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Asked {
    pub id: i64,
    pub start_ms: i64,
    pub end_ms: i64,
    pub due_ms: i64,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// The switch in Settings.
    tell: bool,
    /// Requests that were told about.
    told: Vec<i64>,
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            tell: true,
            told: Vec::new(),
        }
    }
}

impl Kept {
    fn load(file: &Path) -> Self {
        let json = fs::read(file).unwrap_or_default();
        serde_json::from_slice(&json).unwrap_or_default()
    }

    fn save(&self, file: &Path) -> io::Result<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        let part = file.with_extension("tmp");
        fs::write(&part, serde_json::to_vec(self)?)?;
        fs::rename(part, file)
    }

    fn fresh(&self, open: &[Asked]) -> Vec<Asked> {
        let new = |asked: &&Asked| !self.told.contains(&asked.id);
        open.iter().filter(new).copied().collect()
    }

    fn remember(&mut self, shown: &[Asked]) {
        self.told.extend(shown.iter().map(|asked| asked.id));
        let extra = self.told.len().saturating_sub(100);
        self.told.drain(..extra);
    }
}

/// The title and the line under it, or nothing without a request.
fn words<Z: TimeZone>(fresh: &[Asked], zone: &Z) -> Option<(&'static str, String)>
where
    Z::Offset: std::fmt::Display,
{
    let at = |ms: i64| -> Option<DateTime<Z>> { zone.timestamp_millis_opt(ms).single() };
    let first = fresh.iter().min_by_key(|asked| asked.due_ms)?;
    let by = at(first.due_ms)?.format("%-d %B");
    let line = match fresh.len() {
        1 => format!(
            "{} to {}, {}. Answer by {by}.",
            at(first.start_ms)?.format("%H:%M"),
            at(first.end_ms)?.format("%H:%M"),
            at(first.start_ms)?.format("%A"),
        ),
        many => format!("{many} requests. Answer the first by {by}."),
    };
    Some(("Pictures asked for", line))
}

fn file(app: &AppHandle) -> Result<PathBuf, String> {
    let folder = app.path().app_local_data_dir();
    folder
        .map(|folder| folder.join(FILE))
        .map_err(|error| error.to_string())
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Looks for new requests when it is time to, on a thread of its own: the answer can take the server's time.
pub(crate) fn tick(app: &AppHandle) {
    if !cfg!(windows) || locked(&NEXT).is_some_and(|next| Instant::now() < next) {
        return;
    }
    if LOOKING.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let wait = match look(&app) {
            Ok(()) => EVERY,
            Err(_) => AGAIN,
        };
        *locked(&NEXT) = Some(Instant::now() + wait);
        LOOKING.store(false, Ordering::Release);
    });
}

fn look(app: &AppHandle) -> Result<(), String> {
    let file = file(app)?;
    if !Kept::load(&file).tell {
        return Ok(());
    }
    let open = recorder::asked(app)?;
    let _store = locked(&STORE);
    let mut kept = Kept::load(&file);
    let fresh = kept.fresh(&open);
    let Some((title, line)) = words(&fresh, &chrono::Local).filter(|_| kept.tell) else {
        return Ok(());
    };
    let clicked = app.clone();
    show(&app.config().identifier, title, &line, move || {
        let app = clicked.clone();
        tauri::async_runtime::spawn_blocking(move || {
            if let Err(error) = webviews::open_main(&app, Some(PAGE)) {
                eprintln!("parallax-desktop: {error}");
            }
        });
    })?;
    kept.remember(&fresh);
    kept.save(&file).map_err(|error| error.to_string())
}

/// A notification of the app's own, opening `page` when clicked. Failing is not worth stopping anything for: Windows
/// may have notifications off, and a build that was not installed has none.
pub(crate) fn post(app: &AppHandle, title: &str, line: &str, page: &'static str) {
    let clicked = app.clone();
    let shown = show(
        &app.config().identifier,
        &escaped(title),
        &escaped(line),
        move || {
            let app = clicked.clone();
            tauri::async_runtime::spawn_blocking(move || {
                if let Err(error) = webviews::open_main(&app, Some(page)) {
                    eprintln!("parallax-desktop: {error}");
                }
            });
        },
    );
    if let Err(error) = shown {
        eprintln!("parallax-desktop: {error}");
    }
}

/// The text of a notification is XML.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `app_id` is the one the installer's Start menu entry carries. Without such an entry Windows shows nothing.
#[cfg(windows)]
fn show(
    app_id: &str,
    title: &str,
    line: &str,
    clicked: impl Fn() + Send + 'static,
) -> Result<(), String> {
    use windows::core::{IInspectable, HSTRING};
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};

    // A click is only heard while the notification is held.
    static SHOWN: Mutex<Vec<ToastNotification>> = Mutex::new(Vec::new());

    let failed = |error: windows::core::Error| format!("Could not show a notification: {error}");
    // The callers give fixed words, numbers and names of days and months, or text that was escaped.
    let xml = format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{title}</text><text>{line}</text></binding></visual></toast>"
    );
    let toast = XmlDocument::new()
        .and_then(|document| {
            document.LoadXml(&HSTRING::from(xml))?;
            ToastNotification::CreateToastNotification(&document)
        })
        .map_err(failed)?;
    let handler = TypedEventHandler::<ToastNotification, IInspectable>::new(move |_, _| {
        clicked();
        Ok(())
    });
    toast.Activated(&handler).map_err(failed)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app_id))
        .and_then(|notifier| notifier.Show(&toast))
        .map_err(failed)?;
    let mut shown = locked(&SHOWN);
    shown.push(toast);
    let extra = shown.len().saturating_sub(10);
    shown.drain(..extra);
    Ok(())
}

#[cfg(not(windows))]
fn show(_: &str, _: &str, _: &str, _: impl Fn() + Send + 'static) -> Result<(), String> {
    Ok(())
}

/// Whether new picture requests are told about.
#[tauri::command(async)]
pub fn notice_get(app: AppHandle) -> Result<bool, String> {
    Ok(Kept::load(&file(&app)?).tell)
}

#[tauri::command(async)]
pub fn notice_set(app: AppHandle, on: bool) -> Result<bool, String> {
    let file = file(&app)?;
    let _store = locked(&STORE);
    let mut kept = Kept::load(&file);
    kept.tell = on;
    kept.save(&file)
        .map_err(|_| "Could not save that setting.".to_string())?;
    // Looks at the next poll rather than in a quarter of an hour.
    *locked(&NEXT) = None;
    Ok(on)
}

#[cfg(test)]
mod tests {
    use chrono::{FixedOffset, Utc};

    use super::*;

    fn asked(id: i64, start: (u32, u32, u32), due_day: u32) -> Asked {
        let at = |day, hour, minute| {
            let time = Utc.with_ymd_and_hms(2026, 12, day, hour, minute, 0);
            time.unwrap().timestamp_millis()
        };
        let start_ms = at(start.0, start.1, start.2);
        Asked {
            id,
            start_ms,
            end_ms: start_ms + 30 * 60_000,
            due_ms: at(due_day, 14, 40),
        }
    }

    #[test]
    fn one_request_names_its_minutes_and_several_name_their_number() {
        let one = asked(1, (29, 13, 10), 31);
        let zone = FixedOffset::east_opt(3600).unwrap();
        let (title, line) = words(&[one], &zone).unwrap();
        assert_eq!(title, "Pictures asked for");
        assert_eq!(line, "14:10 to 14:40, Tuesday. Answer by 31 December.");
        let later = asked(2, (27, 9, 0), 30);
        let (_, line) = words(&[one, later], &zone).unwrap();
        assert_eq!(line, "2 requests. Answer the first by 30 December.");
        assert!(words(&[], &zone).is_none());
    }

    #[test]
    fn text_of_a_notification_is_escaped() {
        assert_eq!(escaped("a <b> & c"), "a &lt;b&gt; &amp; c");
    }

    #[test]
    fn each_request_is_told_once_also_after_a_restart() {
        let folder = std::env::temp_dir().join(format!("parallax-notice-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let file = folder.join(FILE);
        let mut kept = Kept::load(&file);
        assert!(kept.tell && kept.told.is_empty());

        let open = [asked(1, (29, 13, 0), 31), asked(2, (29, 15, 0), 31)];
        let fresh = kept.fresh(&open);
        assert_eq!(fresh.len(), 2);
        kept.remember(&fresh);
        kept.save(&file).unwrap();

        let kept = Kept::load(&file);
        assert!(kept.fresh(&open).is_empty());
        let more = [open[0], asked(3, (29, 17, 0), 31)];
        assert_eq!(
            kept.fresh(&more).iter().map(|a| a.id).collect::<Vec<_>>(),
            [3]
        );

        let mut kept = Kept {
            tell: false,
            told: (0..100).collect(),
        };
        kept.remember(&[open[0]]);
        assert_eq!((kept.told.len(), kept.told[0]), (100, 1));
        kept.save(&file).unwrap();
        assert_eq!(Kept::load(&file), kept);
        fs::write(&file, "{\"told\":").unwrap();
        assert_eq!(Kept::load(&file), Kept::default());
        let _ = fs::remove_dir_all(&folder);
    }

    /// Shows one and waits for a click: `cargo test -- --ignored --nocapture picture_request_notification`.
    /// A build that was not installed needs `HKCU\Software\Classes\AppUserModelId\app.parallax.desktop` with a
    /// `DisplayName` for that time.
    #[cfg(windows)]
    #[test]
    #[ignore = "shows a Windows notification"]
    fn picture_request_notification_shows_and_hears_a_click() {
        use std::sync::mpsc;

        let (clicked, click) = mpsc::channel();
        let (title, line) = words(&[asked(1, (29, 13, 10), 31)], &chrono::Local).unwrap();
        show("app.parallax.desktop", title, &line, move || {
            let _ = clicked.send(());
        })
        .unwrap();
        println!("shown: {title}: {line}");
        match click.recv_timeout(Duration::from_secs(30)) {
            Ok(()) => println!("clicked"),
            Err(_) => println!("no click"),
        }
    }
}

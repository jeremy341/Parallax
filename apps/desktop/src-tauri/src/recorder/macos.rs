//! Reading one screen or window on macOS 14 or newer, with the screenshot call of ScreenCaptureKit.
//!
//! **Never run on a Mac.** It is type-checked only, and cannot be started without the `untried-recorder` feature.
//!
//! A picture of a screen is made of exactly the windows that were looked at, so one that opens in between is not in
//! it. A picture of a window holds that window alone.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{sel, AllocAnyThread as _};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{
    CGDataProvider, CGDisplayModelNumber, CGDisplaySerialNumber, CGDisplayVendorNumber, CGImage,
    CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess, CGSessionCopyCurrentDictionary,
};
use objc2_foundation::{
    NSArray, NSDictionary, NSError, NSNumber, NSObjectProtocol as _, NSProcessInfo, NSString,
};
use objc2_screen_capture_kit::{
    SCContentFilter, SCScreenshotManager, SCShareableContent, SCStreamConfiguration, SCWindow,
};

use super::encode::{keep, Pixels};
use super::footage::{Clock, Miss, SurfaceKind};
use super::private::in_the_way;
use super::replay::{Grab, Seen};
use super::Source;

pub const SYSTEM: &str = "macos";

/// How long macOS has to list the windows or hand over a picture.
const ANSWER_WAIT: Duration = Duration::from_secs(3);
/// The layer of the icons in the menu bar.
const MENU_BAR_ICONS: isize = 25;
/// What these draw can show what other windows show, so they are never part of a picture.
const LEFT_OUT: [&str; 2] = ["com.apple.notificationcenterui", "com.apple.dock"];

const UNTRIED: &str = "Recording is written for macOS but not yet tried on a Mac, so it cannot be turned on.";
const TOO_OLD: &str = "Recording needs macOS 14 or newer.";
const NOT_ALLOWED: &str = "macOS has not allowed Parallax to record the screen. Allow it in System Settings, Privacy & Security, Screen Recording, then start Parallax again.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The number macOS gives the display, and what the display says it is, because numbers can be given out again.
    Screen { display: u32, made: (u32, u32, u32) },
    Window { window: u32, process: i32 },
}

pub fn clock() -> Clock {
    let read = |which| {
        let mut time = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: only writes the time.
        unsafe { libc::clock_gettime(which, &mut time) };
        time.tv_sec as u64 * 1000 + time.tv_nsec as u64 / 1_000_000
    };
    // The first counts while the Mac sleeps, the second does not.
    Clock {
        total_ms: read(libc::CLOCK_MONOTONIC_RAW),
        awake_ms: read(libc::CLOCK_UPTIME_RAW),
    }
}

pub fn show_on_every_desktop(window: &tauri::WebviewWindow) {
    let _ = window.set_visible_on_all_workspaces(true);
}

pub fn limits() -> (Option<String>, Option<String>) {
    let why = if !cfg!(feature = "untried-recorder") {
        Some(UNTRIED)
    } else if NSProcessInfo::processInfo()
        .operatingSystemVersion()
        .majorVersion
        < 14
    {
        Some(TOO_OLD)
    } else {
        None
    };
    (why.map(ToString::to_string), None)
}

/// Asks macOS for leave to record the screen, which only the user can give.
pub fn permit() -> Result<(), String> {
    if CGPreflightScreenCaptureAccess() || CGRequestScreenCaptureAccess() {
        return Ok(());
    }
    Err(NOT_ALLOWED.to_string())
}

/// Carries what macOS hands to a completion handler to the thread that waits for it.
struct Sent<T>(Option<T>);
// SAFETY: the objects are made by ScreenCaptureKit on a queue of its own and may be used from any thread.
unsafe impl<T> Send for Sent<T> {}

/// Every window and display. `on_screen` leaves out what is minimized, hidden or on another desktop.
fn content(on_screen: bool) -> Option<Retained<SCShareableContent>> {
    let (send, receive) = mpsc::channel();
    let handler = RcBlock::new(move |content: *mut SCShareableContent, _: *mut NSError| {
        // SAFETY: the pointer is valid for the call, and retained to outlive it.
        let _ = send.send(Sent(unsafe { Retained::retain(content) }));
    });
    // SAFETY: the handler takes what the method passes.
    unsafe {
        SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
            false, on_screen, &handler,
        );
    }
    receive.recv_timeout(ANSWER_WAIT).ok()?.0
}

fn picture_of(
    filter: &SCContentFilter,
    size: (f64, f64),
) -> Option<CFRetained<CGImage>> {
    // SAFETY: plain setters and getters of a new object.
    let configuration = unsafe {
        let configuration = SCStreamConfiguration::new();
        let scale = f64::from(filter.pointPixelScale());
        configuration.setWidth((size.0 * scale) as usize);
        configuration.setHeight((size.1 * scale) as usize);
        configuration.setShowsCursor(false);
        // Since macOS 14.2. Sheets and popovers of a window are windows of their own.
        if configuration.respondsToSelector(sel!(setIncludeChildWindows:)) {
            configuration.setIncludeChildWindows(false);
        }
        configuration
    };
    let (send, receive) = mpsc::channel();
    let handler = RcBlock::new(move |image: *mut CGImage, _: *mut NSError| {
        let image = std::ptr::NonNull::new(image);
        // SAFETY: the pointer is valid for the call, and retained to outlive it.
        let _ = send.send(Sent(image.map(|image| unsafe { CFRetained::retain(image) })));
    });
    // SAFETY: the handler takes what the method passes.
    unsafe {
        SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
            filter,
            &configuration,
            Some(&handler),
        );
    }
    receive.recv_timeout(ANSWER_WAIT).ok()?.0
}

/// Every name of the program that owns a window, and the name `private.rs` knows it by.
fn programs(window: &SCWindow) -> Vec<String> {
    let mut names = Vec::new();
    // SAFETY: getters of an object that is held.
    let Some(app) = (unsafe { window.owningApplication() }) else {
        return names;
    };
    // SAFETY: as above.
    let (name, bundle, process) = unsafe {
        (
            app.applicationName().to_string(),
            app.bundleIdentifier().to_string(),
            app.processID(),
        )
    };
    let mut path = [0_u8; 4096];
    // SAFETY: writes at most the length of the buffer.
    let length = unsafe { libc::proc_pidpath(process, path.as_mut_ptr().cast(), path.len() as u32) };
    let executable = path
        .get(..length.max(0) as usize)
        .and_then(|path| Path::new(std::str::from_utf8(path).ok()?).file_name()?.to_str());
    let last = bundle.rsplit('.').next().unwrap_or_default();
    for name in [name.as_str(), last, executable.unwrap_or_default()] {
        let known = match name.to_lowercase().as_str() {
            "google chrome" => "chrome",
            "microsoft edge" | "edgemac" => "msedge",
            "brave browser" => "brave",
            "mullvad browser" => "mullvadbrowser",
            _ => name,
        }
        .to_string();
        for name in [name.to_string(), known] {
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

fn title(window: &SCWindow) -> String {
    // SAFETY: getter of an object that is held.
    unsafe { window.title() }.map_or_else(String::new, |title| title.to_string())
}

fn process(window: &SCWindow) -> i32 {
    // SAFETY: getters of objects that are held.
    unsafe { window.owningApplication().map_or(0, |app| app.processID()) }
}

fn is_ours(window: &SCWindow) -> bool {
    process(window).unsigned_abs() == std::process::id()
}

/// Whether a window is never part of a picture of a screen, without stopping it.
fn is_left_out(window: &SCWindow, programs: &[String]) -> bool {
    // SAFETY: getters of objects that are held.
    let (layer, bundle) = unsafe {
        let bundle = window.owningApplication().map(|app| app.bundleIdentifier().to_string());
        (window.windowLayer(), bundle.unwrap_or_default())
    };
    // A password manager that sits in the menu bar must not stop every picture, so its icon is left out.
    programs.is_empty()
        || LEFT_OUT.contains(&bundle.as_str())
        || layer == MENU_BAR_ICONS
        // The indicator
        || (is_ours(window) && layer > 0)
}

#[derive(Debug, Clone, Copy)]
struct Area {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Area {
    fn overlaps(&self, other: &Area) -> bool {
        self.x < other.x + other.width
            && other.x < self.x + self.width
            && self.y < other.y + other.height
            && other.y < self.y + self.height
    }
}

fn window_area(window: &SCWindow) -> Area {
    // SAFETY: getter of an object that is held.
    let frame = unsafe { window.frame() };
    Area {
        x: frame.origin.x,
        y: frame.origin.y,
        width: frame.size.width,
        height: frame.size.height,
    }
}

fn made(display: u32) -> (u32, u32, u32) {
    (
        CGDisplayVendorNumber(display),
        CGDisplayModelNumber(display),
        CGDisplaySerialNumber(display),
    )
}

/// Every screen and every window a person could pick. Names and sizes only: no picture is taken.
/// Which window is in front is not asked for here, so a snapshot shortcut has to take the screen.
pub fn front() -> Option<isize> {
    None
}

pub fn sources(excluded: &[String]) -> Vec<(Source, Target)> {
    let ready = limits().0.is_none() && CGPreflightScreenCaptureAccess();
    let Some(content) = ready.then(|| content(false)).flatten() else {
        return Vec::new();
    };
    // SAFETY: getters of objects that are held.
    let (displays, windows) = unsafe { (content.displays(), content.windows()) };
    let mut found = Vec::new();
    for (i, display) in displays.iter().enumerate() {
        // SAFETY: getters of an object that is held.
        let (id, frame) = unsafe { (display.displayID(), display.frame()) };
        let source = Source {
            id: format!("screen:{id}"),
            kind: SurfaceKind::Screen,
            name: format!("Screen {}", i + 1),
            app: None,
            width: frame.size.width as u32,
            height: frame.size.height as u32,
            primary: frame.origin.x == 0.0 && frame.origin.y == 0.0,
            minimized: false,
            excluded: false,
        };
        let target = Target::Screen {
            display: id,
            made: made(id),
        };
        found.push((source, target));
    }
    for window in windows.iter() {
        // SAFETY: getters of an object that is held.
        let (id, layer, is_on_screen) =
            unsafe { (window.windowID(), window.windowLayer(), window.isOnScreen()) };
        let name = title(&window);
        if layer != 0 || name.trim().is_empty() || is_ours(&window) {
            continue;
        }
        let programs = programs(&window);
        if programs.is_empty() {
            continue;
        }
        let area = window_area(&window);
        let source = Source {
            id: format!("window:{id}:{}", process(&window)),
            kind: SurfaceKind::Window,
            excluded: in_the_way(excluded, &programs, &name, "").is_some(),
            name,
            app: programs.first().cloned(),
            width: area.width as u32,
            height: area.height as u32,
            primary: false,
            minimized: !is_on_screen,
        };
        let target = Target::Window {
            window: id,
            process: process(&window),
        };
        found.push((source, target));
    }
    found
}

/// The window that was picked, if it is still the same program's.
fn find(content: &SCShareableContent, window: u32, owner: i32) -> Option<Retained<SCWindow>> {
    // SAFETY: getters of objects that are held.
    let windows = unsafe { content.windows() };
    windows
        .iter()
        // SAFETY: as above.
        .find(|w| unsafe { w.windowID() } == window && process(w) == owner)
}

pub fn is_gone(target: &Target) -> bool {
    let Target::Window { window, process } = target else {
        return false;
    };
    content(false).is_some_and(|content| find(&content, *window, *process).is_none())
}

/// Locked, or switched to another user. Also when macOS does not say.
fn session_locked() -> bool {
    let Some(session) = CGSessionCopyCurrentDictionary() else {
        return true;
    };
    let session = CFRetained::as_ptr(&session).as_ptr();
    // SAFETY: a CFDictionary with string keys is an NSDictionary.
    let session = unsafe { &*session.cast::<NSDictionary<NSString, AnyObject>>() };
    let is = |key: &str| {
        let value = session.objectForKey(&NSString::from_str(key))?;
        Some(value.downcast::<NSNumber>().ok()?.boolValue())
    };
    // The second key is there while the screen is locked, and Apple does not document it.
    is("kCGSSessionOnConsoleKey") != Some(true) || is("CGSSessionScreenIsLocked") == Some(true)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Context {
    locked: bool,
    shown: bool,
}

pub fn context(target: &Target) -> Context {
    let shown = match target {
        Target::Screen { display, made: was } => made(*display) == *was,
        Target::Window { .. } => true,
    };
    Context {
        locked: session_locked(),
        shown,
    }
}

/// Why a picture is not taken, besides a `Miss`
enum Not {
    Miss(Miss),
    Private(String),
}

impl From<Miss> for Not {
    fn from(reason: Miss) -> Self {
        Self::Miss(reason)
    }
}

struct Shot {
    image: CFRetained<CGImage>,
    seen: Seen,
}

/// The windows on a display that may be in a picture of it, or what is in the way of one.
fn check_display(
    content: &SCShareableContent,
    area: &Area,
    excluded: &[String],
) -> Result<(Vec<Retained<SCWindow>>, bool), Not> {
    let mut wanted = Vec::new();
    let mut withheld = false;
    // SAFETY: getter of an object that is held.
    for window in unsafe { content.windows() }.iter() {
        if !window_area(&window).overlaps(area) {
            continue;
        }
        let programs = programs(&window);
        if is_left_out(&window, &programs) {
            withheld = true;
            continue;
        }
        if !is_ours(&window) {
            if let Some(app) = in_the_way(excluded, &programs, &title(&window), "") {
                return Err(Not::Private(app));
            }
        }
        wanted.push(window);
    }
    Ok((wanted, withheld))
}

fn grab_screen(display: u32, was: (u32, u32, u32), excluded: &[String]) -> Result<Shot, Not> {
    let now = content(true).ok_or(Miss::Failed)?;
    // SAFETY: getters of objects that are held.
    let found = unsafe { now.displays() }
        .iter()
        .find(|d| unsafe { d.displayID() } == display && made(display) == was)
        .ok_or(Miss::ScreenMissing)?;
    // SAFETY: getter of an object that is held.
    let frame = unsafe { found.frame() };
    let area = Area {
        x: frame.origin.x,
        y: frame.origin.y,
        width: frame.size.width,
        height: frame.size.height,
    };
    let (wanted, withheld) = check_display(&now, &area, excluded)?;
    let wanted: Vec<&SCWindow> = wanted.iter().map(|window| &**window).collect();
    let wanted = NSArray::from_slice(&wanted);
    // SAFETY: a new filter of objects that are held.
    let filter = unsafe {
        SCContentFilter::initWithDisplay_includingWindows(SCContentFilter::alloc(), &found, &wanted)
    };
    let image = picture_of(&filter, (area.width, area.height)).ok_or(Miss::Failed)?;
    let read_ms = clock().total_ms;
    // And what became private while the picture was taken
    let after = content(true).ok_or(Miss::Failed)?;
    check_display(&after, &area, excluded)?;
    let seen = Seen {
        read_ms,
        visible: None,
        withheld,
    };
    Ok(Shot { image, seen })
}

fn grab_window(window: u32, owner: i32, excluded: &[String]) -> Result<Shot, Not> {
    let check = || {
        let now = content(true).ok_or(Miss::Failed)?;
        // Not listed among what is on screen: minimized, hidden or on another desktop.
        let found = find(&now, window, owner).ok_or(Miss::Hidden)?;
        let programs = programs(&found);
        if programs.is_empty() {
            return Err(Not::Private("A window whose program cannot be told".to_string()));
        }
        match in_the_way(excluded, &programs, &title(&found), "") {
            Some(app) => Err(Not::Private(app)),
            None => Ok(found),
        }
    };
    let found = check()?;
    // SAFETY: a new filter of an object that is held.
    let filter = unsafe {
        SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), &found)
    };
    let area = window_area(&found);
    let image = picture_of(&filter, (area.width, area.height)).ok_or(Miss::Failed)?;
    let seen = Seen {
        read_ms: clock().total_ms,
        visible: None,
        withheld: false,
    };
    check()?;
    Ok(Shot { image, seen })
}

/// The pixels of a picture, as ScreenCaptureKit hands them over: blue, green, red and one more byte.
fn encoded(shot: &Shot) -> Result<Grab, Miss> {
    let image = Some(&*shot.image);
    let (width, height) = (CGImage::width(image), CGImage::height(image));
    let stride = CGImage::bytes_per_row(image);
    if CGImage::bits_per_pixel(image) != 32 || width == 0 || height == 0 {
        return Err(Miss::Failed);
    }
    let provider = CGImage::data_provider(image).ok_or(Miss::Failed)?;
    let bytes = CGDataProvider::data(Some(&provider))
        .ok_or(Miss::Failed)?
        .to_vec();
    if bytes.len() < stride * (height - 1) + width * 4 {
        return Err(Miss::Failed);
    }
    let pixels = Pixels {
        bytes: &bytes,
        stride,
        width: width as u32,
        height: height as u32,
    };
    keep(&pixels, shot.seen)
}

/// One picture of the target, or the reason there is none.
pub fn grab(target: &Target, excluded: &[String]) -> Grab {
    if session_locked() {
        return Grab::Miss(Miss::Locked);
    }
    // Without leave macOS hands out no titles, so private windows could not be told.
    if limits().0.is_some() || !CGPreflightScreenCaptureAccess() {
        return Grab::Miss(Miss::Blocked);
    }
    if is_gone(target) {
        return Grab::Gone;
    }
    let shot = match target {
        Target::Screen { display, made } => grab_screen(*display, *made, excluded),
        Target::Window { window, process } => grab_window(*window, *process, excluded),
    };
    if is_gone(target) {
        return Grab::Gone;
    }
    if session_locked() {
        return Grab::Miss(Miss::Locked);
    }
    shot.and_then(|shot| encoded(&shot).map_err(Not::Miss))
        .unwrap_or_else(|not| match not {
            Not::Miss(reason) => Grab::Miss(reason),
            Not::Private(app) => Grab::Private(app),
        })
}

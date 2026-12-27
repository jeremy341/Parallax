//! Reading one screen or window on Windows, with GDI. Only what the user picked is read, and only when asked.

use std::ffi::c_void;
use std::mem::size_of;
use std::path::Path;
use std::ptr::null_mut;
use std::time::Duration;

use windows::core::{w, BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_TIMEOUT, HWND, LPARAM, RECT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWINDOWATTRIBUTE,
};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EnumDisplayDevicesW,
    EnumDisplayMonitors, GdiFlush, GetDC, GetMonitorInfoW, ReleaseDC, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, DIB_RGB_COLORS, DISPLAY_DEVICEW, HBITMAP, HDC, HGDIOBJ, HMONITOR,
    MONITORINFO, MONITORINFOEXW, SRCCOPY,
};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::System::RemoteDesktop::{
    WTSActive, WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfoEx, WTSINFOEXW,
    WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK,
};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, OpenInputDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::System::WindowsProgramming::{QueryInterruptTime, QueryUnbiasedInterruptTime};
use windows::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, FindWindowExW, GetForegroundWindow, GetWindow,
    GetWindowDisplayAffinity, GetWindowLongPtrW, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, IsHungAppWindow, IsIconic, IsWindow, IsWindowVisible,
    SendMessageTimeoutW, SetWindowLongPtrW, EDD_GET_DEVICE_INTERFACE_NAME, GWL_EXSTYLE, GW_OWNER,
    PW_RENDERFULLCONTENT, SMTO_ABORTIFHUNG, WM_NULL, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    WS_EX_TRANSPARENT,
};

use encode::{smallest, use_com, Pixels};

use super::footage::{Clock, Miss, SurfaceKind};
use super::private::{has_private_app_id, in_the_way};
use super::replay::{Grab, Seen};
use super::Source;

#[path = "encode.rs"]
pub(super) mod encode;

pub const SUPPORTED: bool = true;

const MONITORINFOF_PRIMARY: u32 = 1;
/// A window that is closed or minimized fades out for a quarter of a second, and Windows says it is gone from the start.
const FADE: Duration = Duration::from_millis(300);
/// How long a window has to answer before it is not asked to draw itself.
const ANSWER_WAIT: Duration = Duration::from_secs(2);
/// Store apps are drawn by a program of their own inside a window of this one.
const FRAME_HOST: &str = "ApplicationFrameHost";
/// Notifications and previews of windows are drawn by Windows itself and can show what an excluded app or a private
/// window shows. `EnumWindows` leaves most of them out, so they are looked up by class, with the program that has to
/// own them: `ShellExperienceHost` draws notifications, `explorer` the previews of the taskbar and of Alt+Tab.
const SHELL_SURFACES: [(PCWSTR, &[&str]); 5] = [
    (
        w!("Windows.UI.Core.CoreWindow"),
        &["ShellExperienceHost", "ShellHost"],
    ),
    (w!("XamlExplorerHostIslandWindow"), &["explorer"]),
    (w!("TaskListThumbnailWnd"), &["explorer"]),
    (w!("TaskListOverlayWnd"), &["explorer"]),
    (w!("MultitaskingViewFrame"), &["explorer"]),
];
const SHELL_SURFACE: &str = "A Windows notification or preview";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The monitor itself, not its number: Windows hands numbers out again when screens come and go.
    Screen { device: String },
    /// A handle can be reused after the window closes, so the process has to match as well.
    Window { handle: isize, process: u32 },
}

pub fn clock() -> Clock {
    let mut awake = 0;
    // SAFETY: both calls only write the time.
    let total = unsafe {
        let _ = QueryUnbiasedInterruptTime(&mut awake);
        QueryInterruptTime()
    };
    Clock {
        total_ms: total / 10_000,
        awake_ms: awake / 10_000,
    }
}

/// Coordinates in real pixels, whatever scaling the calling thread was set up for.
fn use_real_pixels() {
    // SAFETY: changes the calling thread only.
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// An ordinary window is on one virtual desktop only, so switching to another would hide the indicator while the
/// recording goes on. A tool window is on all of them. Call after showing it, because showing sets the styles again.
pub fn show_on_every_desktop(window: &tauri::WebviewWindow) {
    let Ok(handle) = window.hwnd() else {
        return;
    };
    let window = HWND(handle.0);
    // SAFETY: changes the style of our own window.
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
        let style = style & !(WS_EX_APPWINDOW.0 as isize) | WS_EX_TOOLWINDOW.0 as isize;
        SetWindowLongPtrW(window, GWL_EXSTYLE, style);
    }
}

/// Every screen and every window a person could pick. Names and sizes only: no picture is taken.
pub fn sources(excluded: &[String]) -> Vec<(Source, Target)> {
    use_real_pixels();
    let mut screens = monitors();
    screens.sort_by_key(|m| (!m.primary, m.area.left, m.area.top));
    let main = screens.first().map(|m| m.area).unwrap_or_default();
    let mut found: Vec<(Source, Target)> = screens
        .into_iter()
        .enumerate()
        .map(|(i, m)| {
            let source = Source {
                id: format!("screen:{}", m.device),
                kind: SurfaceKind::Screen,
                name: match beside(&m.area, &main) {
                    Some(place) => format!("Screen {} ({place} the main screen)", i + 1),
                    None => format!("Screen {}", i + 1),
                },
                app: None,
                width: (m.area.right - m.area.left).unsigned_abs(),
                height: (m.area.bottom - m.area.top).unsigned_abs(),
                primary: m.primary,
                minimized: false,
                excluded: false,
            };
            (source, Target::Screen { device: m.device })
        })
        .collect();
    let windows = windows().into_iter();
    found.extend(windows.filter_map(|window| describe_window(window, excluded)));
    found
}

/// Where a screen is, because Windows' own screen numbers are different and two screens often have the same size.
fn beside(area: &RECT, main: &RECT) -> Option<&'static str> {
    if area.right <= main.left {
        Some("left of")
    } else if area.left >= main.right {
        Some("right of")
    } else if area.bottom <= main.top {
        Some("above")
    } else if area.top >= main.bottom {
        Some("below")
    } else {
        None
    }
}

struct Monitor {
    device: String,
    area: RECT,
    primary: bool,
}

fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn collect(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        out: LPARAM,
    ) -> BOOL {
        // SAFETY: `out` is the vector below, which outlives the enumeration.
        unsafe { (*(out.0 as *mut Vec<HMONITOR>)).push(monitor) };
        true.into()
    }
    let mut handles: Vec<HMONITOR> = Vec::new();
    // SAFETY: the callback runs before the call returns.
    let _ = unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM(&mut handles as *mut _ as isize),
        )
    };
    handles.into_iter().filter_map(describe_monitor).collect()
}

fn describe_monitor(handle: HMONITOR) -> Option<Monitor> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: cbSize says that the larger struct was passed.
    let known = unsafe {
        GetMonitorInfoW(
            handle,
            (&mut info as *mut MONITORINFOEXW).cast::<MONITORINFO>(),
        )
    };
    if !known.as_bool() {
        return None;
    }
    let mut display = DISPLAY_DEVICEW {
        cb: size_of::<DISPLAY_DEVICEW>() as u32,
        ..Default::default()
    };
    // SAFETY: szDevice is NUL-terminated by the call above.
    let named = unsafe {
        EnumDisplayDevicesW(
            PCWSTR(info.szDevice.as_ptr()),
            0,
            &mut display,
            EDD_GET_DEVICE_INTERFACE_NAME,
        )
    };
    let device = if named.as_bool() {
        text(&display.DeviceID)
    } else {
        String::new()
    };
    Some(Monitor {
        device: if device.is_empty() {
            text(&info.szDevice)
        } else {
            device
        },
        area: info.monitorInfo.rcMonitor,
        primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
    })
}

fn windows() -> Vec<HWND> {
    unsafe extern "system" fn collect(window: HWND, out: LPARAM) -> BOOL {
        // SAFETY: `out` is the vector below, which outlives the enumeration.
        unsafe { (*(out.0 as *mut Vec<HWND>)).push(window) };
        true.into()
    }
    let mut handles: Vec<HWND> = Vec::new();
    // SAFETY: the callback runs before the call returns.
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&mut handles as *mut _ as isize)) };
    handles
}

/// A top-level window with a title that shows in the taskbar, unless it is one of ours.
fn describe_window(window: HWND, excluded: &[String]) -> Option<(Source, Target)> {
    let process = process_of(window);
    // SAFETY: these calls read a window's properties and fail on a handle that is gone.
    let minimized = unsafe {
        let tool = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0;
        let owned = GetWindow(window, GW_OWNER).is_ok_and(|owner| !owner.is_invalid());
        if tool || owned || process == std::process::id() || !on_screen(window) {
            return None;
        }
        IsIconic(window).as_bool()
    };
    let name = title_of(window);
    if name.trim().is_empty() {
        return None;
    }
    let area = window_area(window)?;
    let programs = programs(window);
    let source = Source {
        id: format!("window:{}:{process}", window.0 as isize),
        kind: SurfaceKind::Window,
        excluded: what_is_in_the_way(excluded, window, &programs, &name).is_some(),
        name,
        app: app_name(process),
        width: (area.right - area.left).unsigned_abs(),
        height: (area.bottom - area.top).unsigned_abs(),
        primary: false,
        minimized,
    };
    let target = Target::Window {
        handle: window.0 as isize,
        process,
    };
    Some((source, target))
}

fn process_of(window: HWND) -> u32 {
    let mut process = 0;
    // SAFETY: writes the id, or leaves it at 0 when the window is gone.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    process
}

fn title_of(window: HWND) -> String {
    let mut title = [0u16; 512];
    // SAFETY: writes at most the length of the buffer. It asks no other program, so it cannot hang.
    let length = unsafe { GetWindowTextW(window, &mut title) }.unsigned_abs() as usize;
    String::from_utf16_lossy(&title[..length])
}

/// The programs that draw a window. Empty if Windows does not say.
fn programs(window: HWND) -> Vec<String> {
    unsafe extern "system" fn collect(window: HWND, out: LPARAM) -> BOOL {
        // SAFETY: `out` is the vector below, which outlives the enumeration.
        unsafe { (*(out.0 as *mut Vec<u32>)).push(process_of(window)) };
        true.into()
    }
    let process = process_of(window);
    let mut names: Vec<String> = app_name(process).into_iter().collect();
    if names.first().is_some_and(|name| name == FRAME_HOST) {
        let mut inside: Vec<u32> = Vec::new();
        // SAFETY: the callback runs before the call returns.
        let _ = unsafe {
            EnumChildWindows(
                Some(window),
                Some(collect),
                LPARAM(&mut inside as *mut _ as isize),
            )
        };
        inside.retain(|other| *other != process);
        inside.sort_unstable();
        inside.dedup();
        names.extend(inside.into_iter().filter_map(app_name));
    }
    names
}

/// The app id a window was given of its own, empty if it has none.
fn app_id(window: HWND) -> String {
    // Without COM the property cannot be read, and the title is all there is.
    let _ = use_com();
    // SAFETY: reads one property, and fails on a window that is gone.
    let value = unsafe {
        SHGetPropertyStoreForWindow::<IPropertyStore>(window)
            .and_then(|store| store.GetValue(&PKEY_AppUserModel_ID))
    };
    value.map(|value| value.to_string()).unwrap_or_default()
}

fn what_is_in_the_way(
    excluded: &[String],
    window: HWND,
    programs: &[String],
    title: &str,
) -> Option<String> {
    let app_id = if has_private_app_id(programs) {
        app_id(window)
    } else {
        String::new()
    };
    in_the_way(excluded, programs, title, &app_id)
}

/// Every top-level window of a class, also the ones of Windows that `EnumWindows` does not list.
fn windows_of_class(class: PCWSTR) -> Vec<HWND> {
    let mut found: Vec<HWND> = Vec::new();
    // Windows that open and close meanwhile can send this round in circles.
    while found.len() < 256 {
        // SAFETY: looks only at classes, so it asks no other program.
        let next = unsafe { FindWindowExW(None, found.last().copied(), class, PCWSTR::null()) };
        match next {
            Ok(window) if !window.is_invalid() => found.push(window),
            _ => break,
        }
    }
    found
}

/// Whether a notification or a preview is on this part of the desktop.
fn shell_surface_on(area: &RECT) -> bool {
    SHELL_SURFACES.iter().any(|(class, hosts)| {
        windows_of_class(*class).into_iter().any(|window| {
            let shows = visible_area(window).is_some_and(|there| {
                // Windows keeps some of them as a single point while there is nothing to show.
                let more_than_a_point =
                    there.right - there.left > 1 && there.bottom - there.top > 1;
                more_than_a_point && overlap(&there, area)
            });
            shows
                && app_name(process_of(window))
                    .is_some_and(|name| hosts.iter().any(|host| host.eq_ignore_ascii_case(&name)))
        })
    })
}

fn app_name(process: u32) -> Option<String> {
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: the buffer and its length match, and the handle is closed.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let read = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(handle);
        read.ok()?;
    }
    let path = String::from_utf16_lossy(&path[..length as usize]);
    let name = Path::new(&path).file_stem()?.to_string_lossy();
    Some(name.into_owned())
}

/// Shown, and not on another virtual desktop. A minimized window still counts.
fn on_screen(window: HWND) -> bool {
    let cloaked: u32 = attribute(window, DWMWA_CLOAKED).unwrap_or(0);
    // SAFETY: reads one flag.
    cloaked == 0 && unsafe { IsWindowVisible(window) }.as_bool()
}

fn attribute<T: Default>(window: HWND, which: DWMWINDOWATTRIBUTE) -> Option<T> {
    let mut value = T::default();
    // SAFETY: the size passed is the size of the value written to.
    unsafe {
        DwmGetWindowAttribute(
            window,
            which,
            (&mut value as *mut T).cast::<c_void>(),
            size_of::<T>() as u32,
        )
    }
    .ok()?;
    Some(value)
}

fn window_area(window: HWND) -> Option<RECT> {
    let mut area = RECT::default();
    // SAFETY: writes the rectangle or fails.
    unsafe { GetWindowRect(window, &mut area) }.ok()?;
    Some(area)
}

fn text(wide: &[u16]) -> String {
    let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

/// Locked, handed over to another user or a remote session, or on the separate desktop Windows uses for sign-in and
/// elevation prompts.
fn locked() -> bool {
    // SAFETY: the desktop handle is closed, and the session buffer is read as what was asked for and freed.
    unsafe {
        match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) {
            Ok(desktop) => {
                let _ = CloseDesktop(desktop);
            }
            Err(_) => return true,
        }
        let mut buffer = PWSTR::null();
        let mut length = 0;
        let asked = WTSQuerySessionInformationW(
            None,
            WTS_CURRENT_SESSION,
            WTSSessionInfoEx,
            &mut buffer,
            &mut length,
        );
        if asked.is_err() || buffer.is_null() {
            return false;
        }
        let info = &*buffer.0.cast::<WTSINFOEXW>();
        let session = &info.Data.WTSInfoExLevel1;
        let locked = info.Level == 1
            && (session.SessionFlags == WTS_SESSIONSTATE_LOCK as i32
                || session.SessionState != WTSActive);
        WTSFreeMemory(buffer.0.cast());
        locked
    }
}

/// What a person would call "something else is on the screen now". Nothing in it is written down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Context {
    locked: bool,
    /// The window in front, if it is on the captured screen. For a captured window, whether that is it.
    front: isize,
    shown: bool,
}

pub fn context(target: &Target) -> Context {
    use_real_pixels();
    // SAFETY: asks for a handle, which can be of a window that is gone by now.
    let front = unsafe { GetForegroundWindow() };
    let (front, shown) = match target {
        Target::Screen { device } => {
            let screen = screen_area(device);
            let is_there = screen
                .zip(visible_area(front))
                .is_some_and(|(screen, area)| overlap(&screen, &area));
            (
                if is_there { front.0 as isize } else { 0 },
                screen.is_some(),
            )
        }
        Target::Window { handle, .. } => {
            let window = HWND(*handle as *mut c_void);
            (isize::from(front == window), visible_area(window).is_some())
        }
    };
    Context {
        locked: locked(),
        front,
        shown,
    }
}

fn overlap(a: &RECT, b: &RECT) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

/// Where a window can be seen, unless it is minimized, hidden or on another virtual desktop.
fn visible_area(window: HWND) -> Option<RECT> {
    // SAFETY: reads one flag, also of a window that is gone.
    if window.is_invalid() || !on_screen(window) || unsafe { IsIconic(window) }.as_bool() {
        return None;
    }
    let area = attribute(window, DWMWA_EXTENDED_FRAME_BOUNDS).or_else(|| window_area(window))?;
    (area.right > area.left && area.bottom > area.top).then_some(area)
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

/// Looks at every window on a part of the desktop. Also at those behind others: whether something shines through a
/// window or past its corners cannot be told, so an excluded app counts as visible until it is minimized or closed.
/// True if one of them refuses to be captured. A notification or preview stops the picture whatever is excluded,
/// because what it shows cannot be told.
fn check_windows(area: &RECT, excluded: &[String]) -> Result<bool, Not> {
    if shell_surface_on(area) {
        return Err(Not::Private(SHELL_SURFACE.to_string()));
    }
    let mut withheld = false;
    for window in windows() {
        let there = visible_area(window).is_some_and(|there| overlap(&there, area));
        if !there || process_of(window) == std::process::id() {
            continue;
        }
        let programs = programs(window);
        if let Some(app) = what_is_in_the_way(excluded, window, &programs, &title_of(window)) {
            return Err(Not::Private(app));
        }
        withheld |= refuses_capture(window);
    }
    Ok(withheld)
}

fn refuses_capture(window: HWND) -> bool {
    let mut affinity = 0;
    // SAFETY: writes one number, or fails on a handle that is gone.
    unsafe { GetWindowDisplayAffinity(window, &mut affinity) }.is_ok() && affinity != 0
}

/// One picture of the target, or the reason there is none.
pub fn grab(target: &Target, excluded: &[String]) -> Grab {
    use_real_pixels();
    if locked() {
        return Grab::Miss(Miss::Locked);
    }
    if is_gone(target) {
        return Grab::Gone;
    }
    let shot = match target {
        Target::Screen { device } => grab_screen(device, excluded),
        Target::Window { handle, .. } => grab_window(HWND(*handle as *mut c_void), excluded),
    };
    // It may have closed while it was being drawn.
    if is_gone(target) {
        return Grab::Gone;
    }
    // A lock that arrived in between would leave a black or half-drawn picture.
    if locked() {
        return Grab::Miss(Miss::Locked);
    }
    let encoded = shot.and_then(|shot| {
        let pixels = shot.canvas.pixels(shot.area).ok_or(Miss::Failed)?;
        Ok(keep(&pixels, shot.seen)?)
    });
    encoded.unwrap_or_else(|not| match not {
        Not::Miss(reason) => Grab::Miss(reason),
        Not::Private(app) => Grab::Private(app),
    })
}

/// Whether the window that was picked no longer exists. This asks Windows and not the window, so it never waits.
pub fn is_gone(target: &Target) -> bool {
    let Target::Window { handle, process } = target else {
        return false;
    };
    let window = HWND(*handle as *mut c_void);
    // SAFETY: only asks whether the handle still names a window.
    !unsafe { IsWindow(Some(window)) }.as_bool() || process_of(window) != *process
}

/// Drawing a window waits for the thread that owns it, however long that is busy, and Windows calls a window hung only
/// after five seconds. So it is first sent a message that asks for nothing. False if that is not answered in time.
fn answers(window: HWND, within: Duration) -> bool {
    let within = u32::try_from(within.as_millis()).unwrap_or(u32::MAX);
    // SAFETY: the message carries nothing, and no result is asked for.
    let sent = unsafe {
        SendMessageTimeoutW(
            window,
            WM_NULL,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            within,
            None,
        )
    };
    // Another failure, as for a window that may not be sent anything, says nothing about whether it answers.
    // SAFETY: reads what the call above left.
    sent.0 != 0 || unsafe { GetLastError() } != ERROR_TIMEOUT
}

/// Where the screen is right now. Nothing if it is gone, or if two screens go by the same name.
fn screen_area(device: &str) -> Option<RECT> {
    let mut found = monitors().into_iter().filter(|m| m.device == device);
    let area = found.next()?.area;
    found.next().is_none().then_some(area)
}

/// What was read, and the part of it that shows.
struct Shot {
    canvas: Canvas,
    area: RECT,
    seen: Seen,
}

fn grab_screen(device: &str, excluded: &[String]) -> Result<Shot, Not> {
    let area = screen_area(device).ok_or(Miss::ScreenMissing)?;
    // Twice, so that a window that was just closed has faded out when the picture is taken.
    check_windows(&area, excluded)?;
    std::thread::sleep(FADE);
    let withheld = check_windows(&area, excluded)?;
    let canvas = Canvas::new(area.right - area.left, area.bottom - area.top).ok_or(Miss::Failed)?;
    // SAFETY: the screen's device context is released after the copy.
    unsafe {
        let screen = GetDC(None);
        let copied = BitBlt(
            canvas.dc,
            0,
            0,
            canvas.width,
            canvas.height,
            Some(screen),
            area.left,
            area.top,
            SRCCOPY,
        );
        ReleaseDC(None, screen);
        copied.map_err(|_| Miss::Failed)?;
    }
    let read_ms = clock().total_ms;
    // Screens that moved in between would leave another screen in the picture.
    if screen_area(device) != Some(area) {
        return Err(Miss::Failed.into());
    }
    // And a window that opened in between would be in it.
    let withheld = check_windows(&area, excluded)? || withheld;
    let whole = RECT {
        left: 0,
        top: 0,
        right: canvas.width,
        bottom: canvas.height,
    };
    let seen = Seen {
        read_ms,
        visible: None,
        withheld,
    };
    Ok(Shot {
        canvas,
        area: whole,
        seen,
    })
}

/// How much of a window can be seen on the screen, in percent. Counts what is in front of it as solid, except what
/// lets clicks through, because that is how overlays are made.
fn percent_visible(window: HWND, area: &RECT) -> u8 {
    // Windows lists them from front to back.
    let in_front = windows().into_iter().take_while(|other| *other != window);
    let solid = in_front.filter(|other| {
        // SAFETY: reads the style, which is 0 for a window that is gone.
        let style = unsafe { GetWindowLongPtrW(*other, GWL_EXSTYLE) } as u32;
        style & WS_EX_TRANSPARENT.0 == 0
    });
    let covers: Vec<RECT> = solid.filter_map(visible_area).collect();
    let screens: Vec<RECT> = monitors().into_iter().map(|m| m.area).collect();
    percent_left(area, &covers, &screens)
}

/// Asks a hundred points of `area` whether they are on a screen and under nothing.
fn percent_left(area: &RECT, covers: &[RECT], screens: &[RECT]) -> u8 {
    let at = |from: i32, to: i32, i: i32| from + (to - from) * (2 * i + 1) / 20;
    let points = (0..100).map(|i| {
        let (x, y) = (i % 10, i / 10);
        (at(area.left, area.right, x), at(area.top, area.bottom, y))
    });
    let is_in = |(x, y): (i32, i32), areas: &[RECT]| {
        let holds = |a: &RECT| (a.left..a.right).contains(&x) && (a.top..a.bottom).contains(&y);
        areas.iter().any(holds)
    };
    let seen = points.filter(|point| is_in(*point, screens) && !is_in(*point, covers));
    seen.count() as u8
}

fn grab_window(window: HWND, excluded: &[String]) -> Result<Shot, Not> {
    let check = || match what_is_in_the_way(excluded, window, &programs(window), &title_of(window))
    {
        Some(app) => Err(Not::Private(app)),
        None => Ok(()),
    };
    check()?;
    // SAFETY: these calls read a window's state and fail on a handle that is gone.
    unsafe {
        if IsIconic(window).as_bool() || !on_screen(window) {
            return Err(Miss::Hidden.into());
        }
        if refuses_capture(window) {
            return Err(Miss::Blocked.into());
        }
        // Drawing asks the window to take part, and a hung one would never answer.
        if IsHungAppWindow(window).as_bool() {
            return Err(Miss::NotResponding.into());
        }
    }
    if !answers(window, ANSWER_WAIT) {
        return Err(Miss::NotResponding.into());
    }
    let area = window_area(window).ok_or(Miss::Failed)?;
    // The window's rectangle includes invisible borders for resizing.
    let frame: RECT = attribute(window, DWMWA_EXTENDED_FRAME_BOUNDS).unwrap_or(area);
    let on_the_screen = percent_visible(window, &frame);
    let canvas = Canvas::new(area.right - area.left, area.bottom - area.top).ok_or(Miss::Failed)?;
    // SAFETY: draws into our own device context.
    if !unsafe { PrintWindow(window, canvas.dc, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)) }
        .as_bool()
    {
        return Err(Miss::Failed.into());
    }
    let seen = Seen {
        read_ms: clock().total_ms,
        visible: Some(on_the_screen),
        withheld: false,
    };
    // A tab or page that became private in between
    check()?;
    // SAFETY: reads one flag.
    if unsafe { IsIconic(window) }.as_bool() || !on_screen(window) {
        return Err(Miss::Hidden.into());
    }
    let visible = RECT {
        left: (frame.left - area.left).max(0),
        top: (frame.top - area.top).max(0),
        right: (frame.right - area.left).min(canvas.width),
        bottom: (frame.bottom - area.top).min(canvas.height),
    };
    Ok(Shot {
        canvas,
        area: visible,
        seen,
    })
}

/// A bitmap in memory that GDI can draw into.
struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    pixels: *const u8,
    width: i32,
    height: i32,
}

impl Canvas {
    fn new(width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // top row first
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: everything created here is freed in `drop`, or right away if the bitmap cannot be made.
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return None;
            }
            let mut pixels = null_mut();
            let Ok(bitmap) =
                CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut pixels, None, 0)
            else {
                let _ = DeleteDC(dc);
                return None;
            };
            let before = SelectObject(dc, bitmap.into());
            Some(Self {
                dc,
                bitmap,
                before,
                pixels: pixels.cast(),
                width,
                height,
            })
        }
    }

    /// The part of the bitmap inside `area`, which must lie within it.
    fn pixels(&self, area: RECT) -> Option<Pixels<'_>> {
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        if width <= 0 || height <= 0 {
            return None;
        }
        let stride = self.width as usize * 4;
        // SAFETY: a 32-bit bitmap has no padding, and GdiFlush finishes any drawing still queued. The bitmap lives as
        // long as `self`, which the pixels borrow, and nothing draws into it meanwhile.
        let pixels = unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts(self.pixels, stride * self.height as usize)
        };
        let from = area.top as usize * stride + area.left as usize * 4;
        Some(Pixels {
            bytes: pixels.get(from..)?,
            stride,
            width: width as u32,
            height: height as u32,
        })
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: a bitmap can only be deleted once it is no longer selected.
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// The picture as it is kept, unless all of it has one colour.
fn keep(pixels: &Pixels<'_>, seen: Seen) -> Result<Grab, Miss> {
    if pixels.is_blank() {
        return Err(Miss::Blank);
    }
    let (width, height) = pixels.kept_size();
    let scaled = (width, height) != (pixels.width, pixels.height);
    let file = smallest(pixels.bgr(width, height), width, height, scaled);
    Ok(Grab::Frame {
        file: file.map_err(|_| Miss::Failed)?,
        width,
        height,
        seen,
    })
}

#[cfg(test)]
mod tests {
    use image::RgbImage;

    use super::*;

    /// The picture as GDI would have drawn it, and what is kept of it.
    fn keep_image(image: &RgbImage) -> Result<Grab, Miss> {
        let bytes: Vec<u8> = image
            .pixels()
            .flat_map(|p| [p.0[2], p.0[1], p.0[0], 0])
            .collect();
        let pixels = Pixels {
            bytes: &bytes,
            stride: image.width() as usize * 4,
            width: image.width(),
            height: image.height(),
        };
        keep(&pixels, Seen::default())
    }

    #[test]
    fn a_picture_with_one_colour_is_not_kept() {
        let mut image = RgbImage::from_pixel(40, 30, image::Rgb([0, 0, 0]));
        assert!(matches!(keep_image(&image), Err(Miss::Blank)));
        image.put_pixel(39, 29, image::Rgb([1, 0, 0]));
        assert!(keep_image(&image).is_ok());
    }

    #[test]
    fn large_pictures_are_scaled_to_fit_and_small_ones_are_left_alone() {
        let size = |width, height| {
            let image = RgbImage::from_fn(width, height, |x, _| image::Rgb([x as u8, 0, 0]));
            let Ok(Grab::Frame {
                file,
                width,
                height,
                ..
            }) = keep_image(&image)
            else {
                panic!("no picture");
            };
            let read = image::load_from_memory(&file).unwrap();
            assert_eq!((read.width(), read.height()), (width, height));
            (width, height)
        };
        assert_eq!(size(3840, 2160), (1920, 1080));
        assert_eq!(size(300, 200), (300, 200));
    }

    #[test]
    fn screens_are_told_apart_by_where_they_are() {
        let screen = |left, top| RECT {
            left,
            top,
            right: left + 1920,
            bottom: top + 1080,
        };
        let main = screen(0, 0);
        assert_eq!(beside(&main, &main), None);
        assert_eq!(beside(&screen(-1920, 200), &main), Some("left of"));
        assert_eq!(beside(&screen(1920, 0), &main), Some("right of"));
        assert_eq!(beside(&screen(100, -1080), &main), Some("above"));
        assert_eq!(beside(&screen(0, 1080), &main), Some("below"));
    }

    /// Captures only a window it opens itself. `cargo test -- --ignored a_covered_window`
    #[test]
    #[ignore = "opens two small windows on the desktop for a moment"]
    fn a_covered_window_is_captured_without_what_covers_it() {
        use windows::core::w;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, PeekMessageW, MSG, PM_REMOVE,
            WINDOW_STYLE, WS_EX_NOACTIVATE, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
        };
        const SS_BLACKRECT: WINDOW_STYLE = WINDOW_STYLE(4);
        let open = |style| unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                w!("STATIC"),
                w!("Parallax recorder test"),
                WS_POPUP | WS_VISIBLE | style,
                40,
                40,
                300,
                120,
                None,
                None,
                None,
                None,
            )
            .unwrap()
        };
        let below = open(WINDOW_STYLE(0));
        let above = open(SS_BLACKRECT);
        for _ in 0..30 {
            let mut message = MSG::default();
            unsafe {
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&message);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let target = |process| Target::Window {
            handle: below.0 as isize,
            process,
        };
        let ours = target(std::process::id());
        let taken = grab(&ours, &[]);
        let covered = context(&ours);
        let other_process = grab(&target(std::process::id() + 1), &[]);
        let own_name = app_name(std::process::id()).unwrap();
        let excluded = grab(&ours, std::slice::from_ref(&own_name));
        unsafe {
            let _ = DestroyWindow(above);
        }
        let uncovered = grab(&ours, &[]);
        unsafe {
            let _ = DestroyWindow(below);
        }
        assert_ne!(context(&ours), covered, "it is gone from the screen");
        let closed = grab(&ours, &[]);

        let Grab::Frame { file, seen, .. } = taken else {
            panic!("no picture");
        };
        assert_eq!(seen.visible, Some(0), "all of it is under the other one");
        assert!(matches!(uncovered, Grab::Frame { seen, .. } if seen.visible == Some(100)));
        assert!(matches!(excluded, Grab::Private(app) if app == own_name));
        let picture = image::load_from_memory(&file).unwrap().to_luma8();
        assert_eq!(picture.dimensions(), (300, 120));
        let dark = picture.pixels().filter(|p| p.0[0] < 128).count();
        assert!(dark > 0, "the text is there");
        assert!(dark < 300 * 120 / 4, "the black window above it is not");
        assert!(matches!(other_process, Grab::Gone));
        assert!(matches!(closed, Grab::Gone));
    }

    /// The window is never shown.
    #[test]
    fn a_window_that_does_not_answer_is_not_asked_to_draw() {
        use std::sync::mpsc;
        use windows::core::w;
        use windows::Win32::System::Threading::GetCurrentThreadId;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, PostThreadMessageW, MSG,
            WM_QUIT, WS_EX_NOACTIVATE, WS_POPUP,
        };
        let (made, window) = mpsc::channel();
        let (free, busy) = mpsc::channel::<()>();
        let owner = std::thread::spawn(move || {
            let window = unsafe {
                CreateWindowExW(
                    WS_EX_NOACTIVATE,
                    w!("STATIC"),
                    w!("Parallax recorder test"),
                    WS_POPUP,
                    0,
                    0,
                    10,
                    10,
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap()
            };
            made.send((window.0 as isize, unsafe { GetCurrentThreadId() }))
                .unwrap();
            // Like a program at work, which looks at no messages.
            busy.recv().unwrap();
            let mut message = MSG::default();
            while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
                unsafe { DispatchMessageW(&message) };
            }
            unsafe { DestroyWindow(window).unwrap() };
        });
        let (handle, thread) = window.recv().unwrap();
        let window = HWND(handle as *mut c_void);
        let asked = std::time::Instant::now();
        assert!(!answers(window, Duration::from_millis(200)));
        assert!(asked.elapsed() < Duration::from_secs(3));
        free.send(()).unwrap();
        assert!(answers(window, Duration::from_secs(10)));
        unsafe { PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0)).unwrap() };
        owner.join().unwrap();
    }

    #[test]
    fn areas_that_only_touch_do_not_overlap() {
        let area = |left, top| RECT {
            left,
            top,
            right: left + 100,
            bottom: top + 100,
        };
        assert!(overlap(&area(0, 0), &area(99, 99)));
        assert!(overlap(&area(0, 0), &area(-50, 20)));
        assert!(!overlap(&area(0, 0), &area(100, 0)));
        assert!(!overlap(&area(0, 0), &area(0, -100)));
    }

    #[test]
    fn what_can_be_seen_leaves_out_what_is_covered_and_off_the_screen() {
        let area = |left, top, right, bottom| RECT {
            left,
            top,
            right,
            bottom,
        };
        let screen = [area(0, 0, 1000, 1000)];
        let window = area(100, 100, 500, 500);
        assert_eq!(percent_left(&window, &[], &screen), 100);
        assert_eq!(percent_left(&window, &screen, &screen), 0);
        let (left, right) = (area(0, 0, 300, 600), area(200, 0, 300, 600));
        assert_eq!(percent_left(&window, &[left, right], &screen), 50);
        let outside = area(800, 0, 1200, 400);
        assert_eq!(percent_left(&outside, &[], &screen), 50);
        assert_eq!(percent_left(&outside, &[], &[]), 0);
    }

    /// The window is never shown.
    #[test]
    fn the_app_id_of_a_window_is_read_from_the_window() {
        use windows::core::w;
        use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, WS_EX_NOACTIVATE, WS_POPUP,
        };
        let window = unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE,
                w!("STATIC"),
                w!("Parallax recorder test"),
                WS_POPUP,
                0,
                0,
                10,
                10,
                None,
                None,
                None,
                None,
            )
            .unwrap()
        };
        assert_eq!(app_id(window), "");
        let id = "Test;PrivateBrowsingAUMID";
        unsafe {
            SHGetPropertyStoreForWindow::<IPropertyStore>(window)
                .and_then(|store| store.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(id)))
                .unwrap();
        }
        let read = app_id(window);
        unsafe { DestroyWindow(window).unwrap() };
        assert_eq!(read, id);
    }

    /// Takes no picture. Shows a notification of Windows that says it is a test, and looks for it. Fails while
    /// notifications are turned off. `cargo test -- --ignored a_notification`
    #[test]
    #[ignore = "shows a Windows notification"]
    fn a_notification_stops_pictures_of_its_screen() {
        const SHOW: &str = "[void][Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]; \
            $xml = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
            $text = $xml.GetElementsByTagName('text'); \
            [void]$text.Item(0).AppendChild($xml.CreateTextNode('Parallax test')); \
            [void]$text.Item(1).AppendChild($xml.CreateTextNode('A test of the recorder. Nothing to do.')); \
            $app = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe'; \
            [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($app).Show((New-Object Windows.UI.Notifications.ToastNotification $xml)); \
            Start-Sleep 8; [Windows.UI.Notifications.ToastNotificationManager]::History.Clear($app)";
        use_real_pixels();
        let main = monitors().into_iter().find(|m| m.primary).unwrap().area;
        assert!(!shell_surface_on(&main), "something is showing already");
        // Windows PowerShell, because the newer one cannot reach the notifications of Windows.
        let mut shower = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", SHOW])
            .spawn()
            .unwrap();
        let asked = std::time::Instant::now();
        while !shell_surface_on(&main) && asked.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(100));
        }
        let found = check_windows(&main, &[]);
        shower.wait().unwrap();
        assert!(matches!(found, Err(Not::Private(app)) if app == SHELL_SURFACE));
    }

    /// Takes no picture. Says whether the app ids of other programs' windows can be read.
    /// `cargo test -- --ignored --nocapture app_ids_of_other`
    #[test]
    #[ignore = "depends on what is open on this computer"]
    fn app_ids_of_other_programs_can_be_read() {
        let others = windows()
            .into_iter()
            .filter(|window| visible_area(*window).is_some())
            .filter(|window| process_of(*window) != std::process::id());
        let ids: Vec<String> = others.map(app_id).filter(|id| !id.is_empty()).collect();
        println!("{} app ids read: {ids:?}", ids.len());
        assert!(!ids.is_empty());
    }

    /// Takes no picture. Says which programs have windows here, to see that Windows names all of them.
    /// `cargo test -- --ignored --nocapture every_visible_window`
    #[test]
    #[ignore = "depends on what is open on this computer"]
    fn every_visible_window_has_a_program() {
        use_real_pixels();
        let started = std::time::Instant::now();
        let seen: Vec<_> = windows()
            .into_iter()
            .filter(|window| visible_area(*window).is_some())
            .map(|window| (programs(window), refuses_capture(window)))
            .collect();
        println!(
            "{} windows in {:?}: {seen:?}",
            seen.len(),
            started.elapsed()
        );
        assert!(seen.iter().all(|(programs, _)| !programs.is_empty()));

        // Excluding any one of them that is on the main screen stops pictures of that screen.
        let main = monitors().into_iter().find(|m| m.primary).unwrap().area;
        assert!(check_windows(&main, &[]).is_ok());
        for window in windows() {
            let there = visible_area(window).is_some_and(|area| overlap(&area, &main));
            if there && process_of(window) != std::process::id() {
                let name = programs(window).pop().unwrap();
                assert!(matches!(
                    check_windows(&main, &[name]),
                    Err(Not::Private(_))
                ));
            }
        }
    }

    /// The whole way of a picture, with the real clock and encryption, in a folder of its own. Captures only a window
    /// it opens itself. `cargo test -- --ignored --nocapture five_real_seconds`
    #[test]
    #[ignore = "opens a small window on the desktop for some seconds"]
    fn five_real_seconds_can_be_saved_and_checked() {
        use super::super::footage::{End, Surface, Why};
        use super::super::replay::{Recorder, LIMIT_BYTES};
        use super::super::seal;
        use windows::core::w;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, PeekMessageW, MSG, PM_REMOVE,
            WINDOW_STYLE, WS_EX_NOACTIVATE, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
        };
        let window = unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                w!("STATIC"),
                w!("Parallax recorder test"),
                WS_POPUP | WS_VISIBLE | WINDOW_STYLE(0),
                40,
                40,
                640,
                400,
                None,
                None,
                None,
                None,
            )
            .unwrap()
        };
        let folder = std::env::temp_dir().join(format!("parallax-real-{}", std::process::id()));
        let wall = || chrono::Utc::now().timestamp_millis();
        let new = || Recorder::new(folder.clone(), seal::OS, LIMIT_BYTES, 15 * 60_000);
        let target = Target::Window {
            handle: window.0 as isize,
            process: std::process::id(),
        };
        let surface = Surface {
            kind: SurfaceKind::Window,
            name: "Parallax recorder test".to_string(),
            app: None,
        };
        let pump = || unsafe {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
        };
        // Until it has drawn itself
        for _ in 0..30 {
            pump();
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut rec = new();
        rec.start(surface, "window:test", clock(), wall()).unwrap();
        let id = rec.run_id().unwrap();
        let picture = |rec: &mut Recorder| {
            let tick = rec.begin_tick(clock(), wall()).unwrap();
            let grab = grab(&target, &[]);
            let saved = tick.save(&grab);
            rec.end_tick(tick, grab, saved);
            rec.disk().run_pending();
        };
        let began = clock().total_ms;
        while clock().total_ms < began + 5_000 {
            pump();
            if rec.next_frame(&id, clock()) == Some(Some(0)) {
                picture(&mut rec);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        rec.hurry(clock(), Why::End);
        picture(&mut rec);
        rec.stop(End::User, clock());
        unsafe {
            let _ = DestroyWindow(window);
        }
        rec.save(15 * 60_000, clock(), wall()).unwrap();
        rec.disk().run_pending();

        // As after a start of the app.
        let mut rec = new();
        rec.load(clock(), wall());
        let list = rec.list(clock());
        let play = rec.playback(&list[0].id, clock()).unwrap();
        println!("{play:#?}");
        let opened: Vec<_> = play
            .frames
            .iter()
            .map(|frame| rec.picture(&list[0].id, frame.n).unwrap().open())
            .collect();
        rec.delete(&list[0].id).unwrap();
        rec.disk().run_pending();
        let _ = std::fs::remove_dir_all(&folder);

        assert!(play.recording.captured_ms >= 4_900, "{play:?}");
        let shots: Vec<_> = play
            .frames
            .iter()
            .map(|f| f.shot.clone().unwrap())
            .collect();
        assert_eq!(shots.first().unwrap().why, Why::Start);
        assert_eq!(shots.last().unwrap().why, Why::End);
        assert!(shots.iter().all(|shot| shot.took_ms < 1_000));
        assert!(shots.iter().all(|shot| shot.visible == Some(100)));
        assert!(opened.iter().all(Result::is_ok), "every digest fits");
    }

    #[test]
    fn the_clock_runs_and_a_closed_window_is_gone() {
        let before = clock();
        std::thread::sleep(std::time::Duration::from_millis(50));
        let after = clock();
        assert!(after.total_ms > before.total_ms);
        assert!(after.awake_ms > before.awake_ms);

        let closed = Target::Window {
            handle: 0,
            process: 1,
        };
        // On a locked computer the lock is noticed first.
        assert!(matches!(
            grab(&closed, &[]),
            Grab::Gone | Grab::Miss(Miss::Locked)
        ));
    }
}

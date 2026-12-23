//! Reading one screen or window on Windows, with GDI. Only what the user picked is read, and only when asked.

use std::ffi::c_void;
use std::mem::size_of;
use std::path::Path;
use std::ptr::null_mut;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, RgbImage};
use windows::core::{BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWINDOWATTRIBUTE,
};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EnumDisplayDevicesW,
    EnumDisplayMonitors, GdiFlush, GetDC, GetMonitorInfoW, ReleaseDC, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, DIB_RGB_COLORS, DISPLAY_DEVICEW, HBITMAP, HDC, HGDIOBJ, HMONITOR,
    MONITORINFO, MONITORINFOEXW, SRCCOPY,
};
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::System::RemoteDesktop::{
    WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfoEx, WTSINFOEXW, WTS_CURRENT_SESSION,
    WTS_SESSIONSTATE_LOCK,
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
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindow, GetWindowDisplayAffinity, GetWindowLongPtrW, GetWindowRect,
    GetWindowTextW, GetWindowThreadProcessId, IsHungAppWindow, IsIconic, IsWindow, IsWindowVisible,
    SetWindowLongPtrW, EDD_GET_DEVICE_INTERFACE_NAME, GWL_EXSTYLE, GW_OWNER, PW_RENDERFULLCONTENT,
    WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};

use super::footage::{Clock, Miss, SurfaceKind};
use super::replay::Grab;
use super::Source;

pub const SUPPORTED: bool = true;

/// Frames are scaled down to fit this, so a 4K screen does not fill the space four times as fast.
const MAX_EDGE: u32 = 1920;
const JPEG_QUALITY: u8 = 80;
const MONITORINFOF_PRIMARY: u32 = 1;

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
pub fn sources() -> Vec<(Source, Target)> {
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
            };
            (source, Target::Screen { device: m.device })
        })
        .collect();
    found.extend(windows().into_iter().filter_map(describe_window));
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
fn describe_window(window: HWND) -> Option<(Source, Target)> {
    let process = process_of(window);
    // SAFETY: these calls read a window's properties and fail on a handle that is gone.
    let (minimized, name) = unsafe {
        let tool = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0;
        let owned = GetWindow(window, GW_OWNER).is_ok_and(|owner| !owner.is_invalid());
        if tool || owned || process == std::process::id() || !on_screen(window) {
            return None;
        }
        let mut title = [0u16; 256];
        let length = GetWindowTextW(window, &mut title).unsigned_abs() as usize;
        (
            IsIconic(window).as_bool(),
            String::from_utf16_lossy(&title[..length]),
        )
    };
    if name.trim().is_empty() {
        return None;
    }
    let area = window_area(window)?;
    let source = Source {
        id: format!("window:{}:{process}", window.0 as isize),
        kind: SurfaceKind::Window,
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

/// Locked, or on the separate desktop Windows uses for sign-in and elevation prompts.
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
        let locked = info.Level == 1
            && info.Data.WTSInfoExLevel1.SessionFlags == WTS_SESSIONSTATE_LOCK as i32;
        WTSFreeMemory(buffer.0.cast());
        locked
    }
}

/// One picture of the target, or the reason there is none.
pub fn grab(target: &Target) -> Grab {
    use_real_pixels();
    if locked() {
        return Grab::Miss(Miss::Locked);
    }
    let shot = match target {
        Target::Screen { device } => grab_screen(device),
        Target::Window { handle, process } => {
            let window = HWND(*handle as *mut c_void);
            // SAFETY: only asks whether the handle still names a window.
            if !unsafe { IsWindow(Some(window)) }.as_bool() || process_of(window) != *process {
                return Grab::Gone;
            }
            grab_window(window)
        }
    };
    // A lock that arrived in between would leave a black or half-drawn picture.
    if locked() {
        return Grab::Miss(Miss::Locked);
    }
    shot.and_then(encode).unwrap_or_else(Grab::Miss)
}

/// Where the screen is right now. Nothing if it is gone, or if two screens go by the same name.
fn screen_area(device: &str) -> Option<RECT> {
    let mut found = monitors().into_iter().filter(|m| m.device == device);
    let area = found.next()?.area;
    found.next().is_none().then_some(area)
}

fn grab_screen(device: &str) -> Result<RgbImage, Miss> {
    let area = screen_area(device).ok_or(Miss::ScreenMissing)?;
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
    // Screens that moved in between would leave another screen in the picture.
    if screen_area(device) != Some(area) {
        return Err(Miss::Failed);
    }
    let whole = RECT {
        left: 0,
        top: 0,
        right: canvas.width,
        bottom: canvas.height,
    };
    canvas.image(whole).ok_or(Miss::Failed)
}

fn grab_window(window: HWND) -> Result<RgbImage, Miss> {
    let mut affinity = 0;
    // SAFETY: these calls read a window's state and fail on a handle that is gone.
    unsafe {
        if IsIconic(window).as_bool() || !on_screen(window) {
            return Err(Miss::Hidden);
        }
        if GetWindowDisplayAffinity(window, &mut affinity).is_ok() && affinity != 0 {
            return Err(Miss::Blocked);
        }
        // Drawing asks the window to take part, and a hung one would never answer.
        if IsHungAppWindow(window).as_bool() {
            return Err(Miss::NotResponding);
        }
    }
    let area = window_area(window).ok_or(Miss::Failed)?;
    let canvas = Canvas::new(area.right - area.left, area.bottom - area.top).ok_or(Miss::Failed)?;
    // SAFETY: draws into our own device context.
    if !unsafe { PrintWindow(window, canvas.dc, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)) }
        .as_bool()
    {
        return Err(Miss::Failed);
    }
    // The window's rectangle includes invisible borders for resizing.
    let frame: RECT = attribute(window, DWMWA_EXTENDED_FRAME_BOUNDS).unwrap_or(area);
    let visible = RECT {
        left: (frame.left - area.left).max(0),
        top: (frame.top - area.top).max(0),
        right: (frame.right - area.left).min(canvas.width),
        bottom: (frame.bottom - area.top).min(canvas.height),
    };
    canvas.image(visible).ok_or(Miss::Failed)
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
    fn image(&self, area: RECT) -> Option<RgbImage> {
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        if width <= 0 || height <= 0 {
            return None;
        }
        let stride = self.width as usize * 4;
        // SAFETY: a 32-bit bitmap has no padding, and GdiFlush finishes any drawing still queued.
        let pixels = unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts(self.pixels, stride * self.height as usize)
        };
        let (left, right) = (area.left as usize * 4, area.right as usize * 4);
        let rows = pixels.chunks_exact(stride);
        let rgb = rows
            .skip(area.top as usize)
            .take(height as usize)
            .flat_map(|row| row[left..right].chunks_exact(4))
            .flat_map(|bgr| [bgr[2], bgr[1], bgr[0]])
            .collect();
        RgbImage::from_raw(width as u32, height as u32, rgb)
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

fn encode(image: RgbImage) -> Result<Grab, Miss> {
    let first = image.get_pixel(0, 0);
    if image.pixels().all(|pixel| pixel == first) {
        return Err(Miss::Blank);
    }
    let mut image = DynamicImage::ImageRgb8(image);
    if image.width().max(image.height()) > MAX_EDGE {
        image = image.resize(MAX_EDGE, MAX_EDGE, FilterType::CatmullRom);
    }
    let mut jpeg = Vec::new();
    image
        .write_with_encoder(JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY))
        .map_err(|_| Miss::Failed)?;
    Ok(Grab::Frame {
        jpeg,
        width: image.width(),
        height: image.height(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_with_one_colour_is_not_kept() {
        let mut image = RgbImage::from_pixel(40, 30, image::Rgb([0, 0, 0]));
        assert!(matches!(encode(image.clone()), Err(Miss::Blank)));
        image.put_pixel(39, 29, image::Rgb([1, 0, 0]));
        assert!(encode(image).is_ok());
    }

    #[test]
    fn large_pictures_are_scaled_to_fit_and_small_ones_are_left_alone() {
        let size = |width, height| {
            let image = RgbImage::from_fn(width, height, |x, _| image::Rgb([x as u8, 0, 0]));
            let Ok(Grab::Frame {
                jpeg,
                width,
                height,
            }) = encode(image)
            else {
                panic!("no picture");
            };
            let read = image::load_from_memory(&jpeg).unwrap();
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
        let taken = grab(&target(std::process::id()));
        let other_process = grab(&target(std::process::id() + 1));
        unsafe {
            let _ = DestroyWindow(above);
            let _ = DestroyWindow(below);
        }
        let closed = grab(&target(std::process::id()));

        let Grab::Frame { jpeg, .. } = taken else {
            panic!("no picture");
        };
        let picture = image::load_from_memory(&jpeg).unwrap().to_luma8();
        assert_eq!(picture.dimensions(), (300, 120));
        let dark = picture.pixels().filter(|p| p.0[0] < 128).count();
        assert!(dark > 0, "the text is there");
        assert!(dark < 300 * 120 / 4, "the black window above it is not");
        assert!(matches!(other_process, Grab::Gone));
        assert!(matches!(closed, Grab::Gone));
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
            grab(&closed),
            Grab::Gone | Grab::Miss(Miss::Locked)
        ));
    }
}

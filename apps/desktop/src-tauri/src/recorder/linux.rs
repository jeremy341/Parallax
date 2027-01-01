//! Reading one screen or window on an X11 desktop. Only what the user picked is read, and only when asked.
//!
//! It needs a compositing manager. With one, every window draws into memory of its own: a window is read from there,
//! also while covered, and what was closed does not stay on the screen. On Wayland an app cannot see which windows
//! are on a shared screen, so there is no recording there at all.
//!
//! **Never run.** It cannot be started without the `untried-recorder` feature until `tests/linux-recorder` has passed.
//!
//! While the windows are looked at and the picture is read, the X server is held, so that nothing can open, move or
//! close in between. Then it is let go and they are looked at once more.

use std::collections::hash_map::{Entry, HashMap};
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use x11rb::connection::{Connection as _, RequestConnection as _};
use x11rb::protocol::composite::ConnectionExt as _;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::res::{ClientIdMask, ClientIdSpec, ConnectionExt as _};
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ClientMessageEvent, ConnectionExt as _, EventMask,
    GrabMode, GrabStatus, ImageFormat, ImageOrder, MapState, Window, WindowClass,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::CURRENT_TIME;
use zbus::blocking::{connection, Connection};
use zbus::zvariant::OwnedValue;

use super::encode::{keep, Pixels};
use super::footage::{Clock, Miss, SurfaceKind};
use super::private::in_the_way;
use super::replay::{Grab, Seen};
use super::Source;

pub const SYSTEM: &str = "linux";

/// A window that closes fades out under most compositors, and is gone for the X server from the start. The screen
/// has to have been quiet for this long.
const FADE: Duration = Duration::from_millis(500);
/// How often a picture of a screen waits again because something opened, closed or moved.
const TRIES: u32 = 3;
/// How long a window has to answer before it is not read.
const ANSWER_WAIT: Duration = Duration::from_secs(2);
/// More windows than this inside one window cannot be looked through.
const MOST_INSIDE: usize = 512;
/// `WM_STATE` of a minimized window, and of one on another desktop
const ICONIC: u32 = 3;
/// Compositors that only put the windows together. Others, like those of GNOME and KDE, also draw notifications,
/// window switchers and overviews themselves, which are no windows and can show what a private window shows.
const PLAIN_COMPOSITORS: [&str; 3] = ["picom", "compton", "xcompmgr"];
/// Programs that only show notifications. What those say cannot be told.
const NOTIFIERS: [&str; 7] = [
    "dunst",
    "deadd-notification-center",
    "lxqt-notificationd",
    "mate-notification-daemon",
    "notification-daemon",
    "notify-osd",
    "xfce4-notifyd",
];
const NOTIFICATION: &str = "A notification";
const UNNAMED: &str = "A window whose program cannot be told";
/// What the screen savers of desktops answer to, on the session bus.
const SAVERS: [(&str, &str); 4] = [
    ("org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver"),
    ("org.gnome.ScreenSaver", "/org/gnome/ScreenSaver"),
    ("org.cinnamon.ScreenSaver", "/org/cinnamon/ScreenSaver"),
    ("org.mate.ScreenSaver", "/org/mate/ScreenSaver"),
];
const BUS_WAIT: Duration = Duration::from_secs(2);

const WAYLAND: &str = "Recording is not available on Wayland. An app there cannot see which windows are on a shared screen, so it could not keep private programs out of the pictures. It works in an X11 session.";
const UNTRIED: &str = "Recording is written for Linux but not yet tried there, so it cannot be turned on.";
const NO_SERVER: &str = "No X server answers, so there is nothing to record.";
const OLD_SERVER: &str = "This X server lacks an extension that recording needs (Composite, RandR 1.5 or X-Resource).";
const NO_COMPOSITOR: &str = "Recording needs a compositing window manager, or a compositor such as picom. Without one, a window that was closed can stay visible on the screen.";
const NO_LOGIN: &str = "Recording needs logind (systemd or elogind) to tell when the screen is locked, and it does not answer.";
const NO_SCREENS: &str = "Whole screens cannot be recorded with this desktop, because it draws notifications and window previews itself, where Parallax cannot see what they show. Single windows can.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The monitor by the name of its output
    Screen { name: String },
    /// An id can be used again after the window closes, so the process has to match as well.
    Window { window: Window, process: u32 },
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
    Clock {
        total_ms: read(libc::CLOCK_BOOTTIME),
        awake_ms: read(libc::CLOCK_MONOTONIC),
    }
}

/// GTK keeps a window like this on every desktop.
pub fn show_on_every_desktop(window: &tauri::WebviewWindow) {
    let _ = window.set_visible_on_all_workspaces(true);
}

/// An X server has no leave to ask for.
pub fn permit() -> Result<(), String> {
    Ok(())
}

/// Why nothing can be recorded here, and why whole screens cannot.
pub fn limits() -> (Option<String>, Option<String>) {
    let why = |words: &str| (Some(words.to_string()), None);
    let is_set = |name| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    // An X server under Wayland shows none of the windows that are not its own.
    if is_set("WAYLAND_DISPLAY")
        || std::env::var("XDG_SESSION_TYPE").is_ok_and(|kind| kind == "wayland")
    {
        return why(WAYLAND);
    }
    if !cfg!(feature = "untried-recorder") {
        return why(UNTRIED);
    }
    let Some(x) = X::open() else {
        return why(NO_SERVER);
    };
    if !matches!(x.conn.extension_information("XWAYLAND"), Ok(None)) {
        return why(WAYLAND);
    }
    if !x.has_extensions() {
        return why(OLD_SERVER);
    }
    let Some(compositor) = x.compositor() else {
        return why(NO_COMPOSITOR);
    };
    if of_session("Active").is_none() {
        return why(NO_LOGIN);
    }
    let plain = PLAIN_COMPOSITORS.contains(&compositor.as_str());
    (None, (!plain).then(|| NO_SCREENS.to_string()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Area {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl Area {
    fn overlaps(&self, other: &Area) -> bool {
        self.x < other.x + other.width
            && other.x < self.x + self.width
            && self.y < other.y + other.height
            && other.y < self.y + self.height
    }

    fn holds(&self, x: i32, y: i32) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

struct Monitor {
    name: String,
    area: Area,
    primary: bool,
}

/// What is known about one window of the desktop and everything inside it: the frame of the window manager, the
/// window of the program, and what other programs have put into that.
#[derive(Debug, Default)]
struct Facts {
    /// Every name of every program that drew into it, those of the innermost windows first
    programs: Vec<String>,
    titles: Vec<String>,
    /// A program in it has no name at all.
    unnamed: bool,
    notification: bool,
    /// The window of Parallax itself
    ours: bool,
}

struct X {
    conn: RustConnection,
    screen: usize,
    root: Window,
}

/// Holds the X server, so that no other program changes anything until this is dropped.
struct Held<'a>(&'a X);

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let _ = self.0.conn.ungrab_server();
        let _ = self.0.conn.flush();
    }
}

impl X {
    fn open() -> Option<Self> {
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(screen)?.root;
        Some(Self { conn, screen, root })
    }

    fn has_extensions(&self) -> bool {
        let composite = self.conn.composite_query_version(0, 4);
        let composite = composite.ok().and_then(|asked| asked.reply().ok());
        let randr = self.conn.randr_query_version(1, 5);
        let randr = randr.ok().and_then(|asked| asked.reply().ok());
        let res = self.conn.res_query_version(1, 2);
        let res = res.ok().and_then(|asked| asked.reply().ok());
        composite.is_some_and(|v| (v.major_version, v.minor_version) >= (0, 2))
            && randr.is_some_and(|v| (v.major_version, v.minor_version) >= (1, 5))
            && res.is_some_and(|v| (v.server_major, v.server_minor) >= (1, 2))
    }

    fn hold(&self) -> Option<Held<'_>> {
        self.conn.grab_server().ok()?;
        Some(Held(self))
    }

    fn atom(&self, name: &str) -> Option<u32> {
        let asked = self.conn.intern_atom(false, name.as_bytes()).ok()?;
        Some(asked.reply().ok()?.atom)
    }

    /// Empty if the window has no such property. Nothing if it could not be asked.
    fn property(&self, window: Window, name: &str) -> Option<Vec<u8>> {
        let atom = self.atom(name)?;
        let asked = self
            .conn
            .get_property(false, window, atom, AtomEnum::ANY, 0, 1024);
        Some(asked.ok()?.reply().ok()?.value)
    }

    fn numbers(&self, window: Window, name: &str) -> Option<Vec<u32>> {
        let bytes = self.property(window, name)?;
        Some(
            bytes
                .chunks_exact(4)
                .map(|n| u32::from_ne_bytes([n[0], n[1], n[2], n[3]]))
                .collect(),
        )
    }

    fn title(&self, window: Window) -> Option<String> {
        let mut bytes = self.property(window, "_NET_WM_NAME")?;
        if bytes.is_empty() {
            bytes = self.property(window, "WM_NAME")?;
        }
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn children(&self, window: Window) -> Option<Vec<Window>> {
        let asked = self.conn.query_tree(window).ok()?;
        Some(asked.reply().ok()?.children)
    }

    /// The window and everything inside it, the outermost first.
    fn inside(&self, window: Window) -> Option<Vec<Window>> {
        let mut found = vec![window];
        let mut next = 0;
        while next < found.len() {
            found.extend(self.children(found[next])?);
            if found.len() > MOST_INSIDE {
                return None;
            }
            next += 1;
        }
        Some(found)
    }

    /// The window of the root that `window` is in, itself if it has no frame.
    fn outermost(&self, mut window: Window) -> Option<Window> {
        for _ in 0..32 {
            let tree = self.conn.query_tree(window).ok()?.reply().ok()?;
            if tree.parent == self.root {
                return Some(window);
            }
            if tree.parent == x11rb::NONE {
                return None;
            }
            window = tree.parent;
        }
        None
    }

    /// Whether a window of the root is shown, and draws anything.
    fn is_shown(&self, window: Window) -> Option<bool> {
        let known = self.conn.get_window_attributes(window).ok()?.reply().ok()?;
        Some(known.map_state == MapState::VIEWABLE && known.class != WindowClass::INPUT_ONLY)
    }

    /// Where a window of the root is, its border included.
    fn area(&self, window: Window) -> Option<Area> {
        let g = self.conn.get_geometry(window).ok()?.reply().ok()?;
        let border = 2 * i32::from(g.border_width);
        Some(Area {
            x: g.x.into(),
            y: g.y.into(),
            width: i32::from(g.width) + border,
            height: i32::from(g.height) + border,
        })
    }

    /// The process of the program that made a window, as the server knows it. Nothing for one on another computer.
    fn process(&self, window: Window) -> Option<u32> {
        let spec = ClientIdSpec {
            client: window,
            mask: ClientIdMask::LOCAL_CLIENT_PID,
        };
        let asked = self.conn.res_query_client_ids(&[spec]).ok()?;
        let ids = asked.reply().ok()?.ids;
        ids.first()?.value.first().copied().filter(|pid| *pid != 0)
    }

    fn facts(&self, top: Window) -> Option<Facts> {
        let kind = self.atom("_NET_WM_WINDOW_TYPE_NOTIFICATION")?;
        let mask = self.conn.setup().resource_id_mask;
        let mut facts = Facts::default();
        // Whether each program in it was given a name
        let mut named: HashMap<u32, bool> = HashMap::new();
        for window in self.inside(top)?.into_iter().rev() {
            let owner = window & !mask;
            if let Entry::Vacant(first) = named.entry(owner) {
                let process = self.process(window);
                facts.ours |= process == Some(std::process::id());
                let name = process.and_then(program);
                first.insert(name.is_some());
                add_names(&mut facts.programs, name.as_deref());
            }
            // The class names a program too, also one on another computer.
            let class = self.property(window, "WM_CLASS")?;
            for part in class.split(|byte| *byte == 0).filter(|part| !part.is_empty()) {
                add_names(&mut facts.programs, Some(&String::from_utf8_lossy(part)));
                named.insert(owner, true);
            }
            let title = self.title(window)?;
            if !title.is_empty() {
                facts.titles.push(title);
            }
            facts.notification |= self
                .numbers(window, "_NET_WM_WINDOW_TYPE")?
                .contains(&kind);
        }
        facts.unnamed = named.values().any(|named| !named);
        facts.notification |= facts
            .programs
            .iter()
            .any(|name| NOTIFIERS.contains(&name.as_str()));
        Some(facts)
    }

    /// The shown windows of the root, the one at the back first.
    fn shown(&self) -> Option<Vec<(Window, Area)>> {
        let mut out = Vec::new();
        for window in self.children(self.root)? {
            if self.is_shown(window)? {
                out.push((window, self.area(window)?));
            }
        }
        Some(out)
    }

    /// Looks at every window on a part of the desktop, also at those behind others: whether something shines through
    /// cannot be told.
    fn check(&self, area: &Area, excluded: &[String]) -> Result<(), Not> {
        for (window, there) in self.shown().ok_or(Miss::Failed)? {
            if !there.overlaps(area) {
                continue;
            }
            let facts = self.facts(window).ok_or(Miss::Failed)?;
            if let Some(app) = judge(&facts, excluded).filter(|_| !facts.ours) {
                return Err(Not::Private(app));
            }
        }
        Ok(())
    }

    fn monitors(&self) -> Option<Vec<Monitor>> {
        let asked = self.conn.randr_get_monitors(self.root, true).ok()?;
        asked
            .reply()
            .ok()?
            .monitors
            .into_iter()
            .map(|monitor| {
                let name = self.conn.get_atom_name(monitor.name).ok()?.reply().ok()?;
                Some(Monitor {
                    name: String::from_utf8_lossy(&name.name).into_owned(),
                    area: Area {
                        x: monitor.x.into(),
                        y: monitor.y.into(),
                        width: monitor.width.into(),
                        height: monitor.height.into(),
                    },
                    primary: monitor.primary,
                })
            })
            .collect()
    }

    /// Where the screen is right now. Nothing if it is gone, or if two screens go by the same name.
    fn monitor(&self, name: &str) -> Option<Area> {
        let mut found = self.monitors()?.into_iter().filter(|m| m.name == name);
        let area = found.next()?.area;
        found.next().is_none().then_some(area)
    }

    /// The compositing manager, by the name of its program.
    fn compositor(&self) -> Option<String> {
        let selection = self.atom(&format!("_NET_WM_CM_S{}", self.screen))?;
        let asked = self.conn.get_selection_owner(selection).ok()?;
        let owner = asked.reply().ok()?.owner;
        if owner == x11rb::NONE {
            return None;
        }
        Some(self.process(owner).and_then(program).unwrap_or_default())
    }

    /// Whether another program holds the keyboard, as every screen locker has to. Also an open menu does, and some
    /// games and remote desktops: there is no picture then either.
    fn keyboard_held(&self) -> bool {
        // Keys pressed while it is held here are queued and go where they belong once it is let go.
        let asked = self.conn.grab_keyboard(
            false,
            self.root,
            CURRENT_TIME,
            GrabMode::ASYNC,
            GrabMode::SYNC,
        );
        let status = asked.ok().and_then(|asked| asked.reply().ok());
        if status.is_some_and(|reply| reply.status == GrabStatus::SUCCESS) {
            let _ = self.conn.ungrab_keyboard(CURRENT_TIME);
            let _ = self.conn.flush();
            return false;
        }
        true
    }

    /// Asks to hear of windows that open, close and move.
    fn watch(&self) -> Option<()> {
        let events =
            ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_NOTIFY);
        let asked = self.conn.change_window_attributes(self.root, &events);
        asked.ok()?.check().ok()
    }

    /// Whether any did since the last look.
    fn changed(&self) -> bool {
        // Makes sure that what the server has to tell is here.
        let asked = self.conn.get_input_focus();
        if asked.ok().and_then(|asked| asked.reply().ok()).is_none() {
            return true;
        }
        let mut changed = false;
        loop {
            match self.conn.poll_for_event() {
                Ok(Some(event)) => {
                    changed |= matches!(
                        event,
                        Event::MapNotify(_)
                            | Event::UnmapNotify(_)
                            | Event::DestroyNotify(_)
                            | Event::ReparentNotify(_)
                            | Event::ConfigureNotify(_)
                            | Event::CirculateNotify(_)
                    );
                }
                Ok(None) => return changed,
                Err(_) => return true,
            }
        }
    }

    /// Asks a window that knows how to answer whether it is still at work. One that is not has not drawn what is new
    /// of it, and could still hold what was on the screen there. True for one that does not know.
    fn answers(&self, window: Window, within: Duration) -> Option<bool> {
        let protocols = self.atom("WM_PROTOCOLS")?;
        let ping = self.atom("_NET_WM_PING")?;
        if !self.numbers(window, "WM_PROTOCOLS")?.contains(&ping) {
            return Some(true);
        }
        self.watch()?;
        let asked = ClientMessageEvent::new(32, window, protocols, [ping, 1, window, 0, 0]);
        self.conn
            .send_event(false, window, EventMask::NO_EVENT, asked)
            .ok()?;
        self.conn.flush().ok()?;
        let until = Instant::now() + within;
        while Instant::now() < until {
            match self.conn.poll_for_event().ok()? {
                Some(Event::ClientMessage(answer))
                    if answer.type_ == protocols && answer.data.as_data32()[2] == window =>
                {
                    return Some(true)
                }
                Some(_) => {}
                None => std::thread::sleep(Duration::from_millis(10)),
            }
        }
        Some(false)
    }

    /// The pixels of a part of a window or pixmap, as rows of blue, green, red and an unused byte.
    fn read(&self, from: u32, area: &Area) -> Option<Vec<u8>> {
        let asked = self
            .conn
            .get_image(
                ImageFormat::Z_PIXMAP,
                from,
                area.x.try_into().ok()?,
                area.y.try_into().ok()?,
                area.width.try_into().ok()?,
                area.height.try_into().ok()?,
                u32::MAX,
            )
            .ok()?;
        let image = asked.reply().ok()?;
        let setup = self.conn.setup();
        let format = setup.pixmap_formats.iter().find(|f| f.depth == image.depth)?;
        let fits = format.bits_per_pixel == 32
            && setup.image_byte_order == ImageOrder::LSB_FIRST
            && image.data.len() == area.width as usize * area.height as usize * 4;
        fits.then_some(image.data)
    }
}

/// The file name of a program, or the short name the kernel has for one of another user.
fn program(process: u32) -> Option<String> {
    let proc = Path::new("/proc").join(process.to_string());
    let exe = std::fs::read_link(proc.join("exe")).ok();
    let name = exe.and_then(|exe| {
        let name = exe.file_name()?.to_string_lossy().into_owned();
        // As the kernel writes it once the file was replaced by an update.
        Some(name.trim_end_matches(" (deleted)").to_string())
    });
    let name = name.or_else(|| std::fs::read_to_string(proc.join("comm")).ok())?;
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// Adds a name, and the name `private.rs` knows the same program by. Linux packages call browsers many things.
fn add_names(names: &mut Vec<String>, name: Option<&str>) {
    let Some(name) = name else {
        return;
    };
    let lower = name.to_lowercase();
    let short = ["-bin", "-esr", ".real", "-stable", "-beta", "-unstable", "-dev", "-nightly"]
        .iter()
        .fold(lower.as_str(), |name, ending| {
            name.strip_suffix(ending).unwrap_or(name)
        });
    let known = match short {
        "google-chrome" => "chrome",
        "chromium-browser" => "chromium",
        "brave-browser" => "brave",
        "microsoft-edge" => "msedge",
        "mullvad-browser" => "mullvadbrowser",
        "org.mozilla.firefox" => "firefox",
        "io.gitlab.librewolf-community" => "librewolf",
        "app.zen_browser.zen" | "zen-browser" => "zen",
        short => short,
    };
    for name in [name, known] {
        if !names.iter().any(|there| there == name) {
            names.push(name.to_string());
        }
    }
}

/// What to call a window that must not be in a picture, or nothing if it may be.
fn judge(facts: &Facts, excluded: &[String]) -> Option<String> {
    if facts.notification {
        return Some(NOTIFICATION.to_string());
    }
    if facts.unnamed || facts.programs.is_empty() {
        return Some(UNNAMED.to_string());
    }
    let none = [String::new()];
    let titles = if facts.titles.is_empty() {
        &none[..]
    } else {
        &facts.titles[..]
    };
    titles
        .iter()
        .find_map(|title| in_the_way(excluded, &facts.programs, title, ""))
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

/// Every screen and every window a person could pick. Names and sizes only: no picture is taken.
/// Which window is in front is not asked for here, so a snapshot shortcut has to take the screen.
pub fn front() -> Option<isize> {
    None
}

pub fn sources(excluded: &[String]) -> Vec<(Source, Target)> {
    let (off, no_screens) = limits();
    let Some(x) = X::open().filter(|_| off.is_none()) else {
        return Vec::new();
    };
    let mut monitors = x.monitors().unwrap_or_default();
    monitors.sort_by_key(|m| (!m.primary, m.area.x, m.area.y));
    let screens = monitors.into_iter().enumerate().map(|(i, m)| {
        let source = Source {
            id: format!("screen:{}", m.name),
            kind: SurfaceKind::Screen,
            name: format!("Screen {} ({})", i + 1, m.name),
            app: None,
            width: m.area.width.unsigned_abs(),
            height: m.area.height.unsigned_abs(),
            primary: m.primary,
            minimized: false,
            excluded: false,
        };
        (source, Target::Screen { name: m.name })
    });
    let mut found: Vec<(Source, Target)> = screens.filter(|_| no_screens.is_none()).collect();
    let tops = x.children(x.root).unwrap_or_default().into_iter().rev();
    found.extend(tops.filter_map(|top| describe_window(&x, top, excluded)));
    found
}

/// The window of a program in a window of the root, if a window manager looks after it.
fn client(x: &X, top: Window) -> Option<(Window, u32)> {
    x.inside(top)?.into_iter().find_map(|window| {
        let state = *x.numbers(window, "WM_STATE")?.first()?;
        Some((window, state))
    })
}

/// A window with a title that a taskbar would show, unless it is one of ours.
fn describe_window(x: &X, top: Window, excluded: &[String]) -> Option<(Source, Target)> {
    let (window, state) = client(x, top)?;
    let skipped = [
        ("_NET_WM_WINDOW_TYPE", "_NET_WM_WINDOW_TYPE_DESKTOP"),
        ("_NET_WM_WINDOW_TYPE", "_NET_WM_WINDOW_TYPE_DOCK"),
        ("_NET_WM_STATE", "_NET_WM_STATE_SKIP_TASKBAR"),
    ];
    for (property, value) in skipped {
        if x.numbers(window, property)?.contains(&x.atom(value)?) {
            return None;
        }
    }
    let name = x.title(window)?;
    let facts = x.facts(top)?;
    if name.trim().is_empty() || facts.ours {
        return None;
    }
    let area = x.area(top)?;
    // An id is used again after its window closes. Without the process there is no telling the next one apart.
    let process = x.process(window)?;
    let source = Source {
        id: format!("window:{window}:{process}"),
        kind: SurfaceKind::Window,
        name,
        app: program(process),
        width: area.width.unsigned_abs(),
        height: area.height.unsigned_abs(),
        primary: false,
        minimized: state == ICONIC || !x.is_shown(top)?,
        excluded: judge(&facts, excluded).is_some(),
    };
    let target = Target::Window { window, process };
    Some((source, target))
}

/// Whether the window that was picked no longer exists. This asks the X server and not the window.
pub fn is_gone(target: &Target) -> bool {
    let Target::Window { window, process } = target else {
        return false;
    };
    let Some(x) = X::open() else {
        return false;
    };
    let asked = x.conn.get_window_attributes(*window);
    let there = asked.ok().is_some_and(|asked| asked.reply().is_ok());
    !there || x.process(*window) != Some(*process)
}

/// One connection to a bus, made when it is first needed.
fn connected(
    kept: &'static OnceLock<Connection>,
    builder: fn() -> zbus::Result<connection::Builder<'static>>,
) -> Option<&'static Connection> {
    if let Some(bus) = kept.get() {
        return Some(bus);
    }
    let bus = builder().ok()?.method_timeout(BUS_WAIT).build().ok()?;
    Some(kept.get_or_init(|| bus))
}

fn system_bus() -> Option<&'static Connection> {
    static BUS: OnceLock<Connection> = OnceLock::new();
    connected(&BUS, connection::Builder::system)
}

fn session_bus() -> Option<&'static Connection> {
    static BUS: OnceLock<Connection> = OnceLock::new();
    connected(&BUS, connection::Builder::session)
}

/// One yes or no about the login session this runs in. Nothing if logind cannot be asked.
fn of_session(name: &str) -> Option<bool> {
    let reply = system_bus()?
        .call_method(
            Some("org.freedesktop.login1"),
            "/org/freedesktop/login1/session/auto",
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.freedesktop.login1.Session", name),
        )
        .ok()?;
    let value: OwnedValue = reply.body().deserialize().ok()?;
    bool::try_from(value).ok()
}

/// Locked, or switched away to another user or console. Also when that cannot be told.
fn session_locked() -> bool {
    of_session("Active") != Some(true) || of_session("LockedHint") != Some(false) || saver_is_on()
}

/// Whether a screen saver is on, or one that runs cannot be asked.
fn saver_is_on() -> bool {
    let Some(bus) = session_bus() else {
        return true;
    };
    SAVERS.iter().any(|(name, path)| {
        // Asked of those that run only, so that none is started by the question.
        let running = bus
            .call_method(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                Some("org.freedesktop.DBus"),
                "NameHasOwner",
                &(name,),
            )
            .and_then(|reply| reply.body().deserialize::<bool>());
        match running {
            Ok(false) => return false,
            Ok(true) => {}
            Err(_) => return true,
        }
        let active = bus
            .call_method(Some(*name), *path, Some(*name), "GetActive", &())
            .and_then(|reply| reply.body().deserialize::<bool>());
        active.unwrap_or_else(|error| !cannot_say(&error))
    })
}

/// GNOME has a program that takes the name of the common screen saver and only says that it cannot tell. The other
/// names and logind are asked then.
fn cannot_say(error: &zbus::Error) -> bool {
    let zbus::Error::MethodError(name, _, _) = error else {
        return false;
    };
    matches!(
        name.as_str(),
        "org.freedesktop.DBus.Error.NotSupported" | "org.freedesktop.DBus.Error.UnknownMethod"
    )
}

/// What a person would call "something else is on the screen now". Nothing in it is written down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Context {
    locked: bool,
    /// The window in front, if it is on the captured screen. For a captured window, whether that is it.
    front: Window,
    shown: bool,
}

pub fn context(target: &Target) -> Context {
    let mut context = Context {
        locked: session_locked(),
        front: x11rb::NONE,
        shown: false,
    };
    let Some(x) = X::open() else {
        return context;
    };
    let front = x
        .numbers(x.root, "_NET_ACTIVE_WINDOW")
        .and_then(|numbers| numbers.first().copied())
        .unwrap_or(x11rb::NONE);
    let area_of = |window| x.outermost(window).and_then(|top| x.area(top));
    match target {
        Target::Screen { name } => {
            let screen = x.monitor(name);
            let is_there = screen
                .zip(area_of(front))
                .is_some_and(|(screen, area)| screen.overlaps(&area));
            context.front = if is_there { front } else { x11rb::NONE };
            context.shown = screen.is_some();
        }
        Target::Window { window, .. } => {
            context.front = (front == *window).into();
            let top = x.outermost(*window);
            context.shown = top.and_then(|top| x.is_shown(top)) == Some(true);
        }
    }
    context
}

/// What was read, and the size of it.
struct Shot {
    pixels: Vec<u8>,
    width: i32,
    height: i32,
    seen: Seen,
}

fn grab_screen(x: &X, name: &str, excluded: &[String]) -> Result<Shot, Not> {
    let area = x.monitor(name).ok_or(Miss::ScreenMissing)?;
    x.watch().ok_or(Miss::Failed)?;
    for _ in 0..TRIES {
        {
            let _held = x.hold().ok_or(Miss::Failed)?;
            x.check(&area, excluded)?;
            x.changed();
        }
        std::thread::sleep(FADE);
        let held = x.hold().ok_or(Miss::Failed)?;
        // What the compositor still shows of something that has just gone is not in the list of windows any more.
        if x.changed() {
            continue;
        }
        if x.keyboard_held() {
            return Err(Miss::Locked.into());
        }
        if x.monitor(name) != Some(area) {
            return Err(Miss::Failed.into());
        }
        x.check(&area, excluded)?;
        let pixels = x.read(x.root, &area).ok_or(Miss::Failed)?;
        let seen = Seen {
            read_ms: clock().total_ms,
            visible: None,
            withheld: false,
        };
        // A page can be drawn before its title says what it is. What was held back while reading is heard now.
        drop(held);
        x.check(&area, excluded)?;
        return Ok(Shot {
            pixels,
            width: area.width,
            height: area.height,
            seen,
        });
    }
    Err(Miss::Failed.into())
}

/// How much of a window can be seen on the screen, in percent. Asks a hundred points of it whether they are on a
/// screen and under nothing.
fn percent_visible(area: &Area, covers: &[Area], screens: &[Area]) -> u8 {
    let at = |from: i32, length: i32, i: i32| from + length * (2 * i + 1) / 20;
    let points = (0..100).map(|i| {
        let x = at(area.x, area.width, i % 10);
        (x, at(area.y, area.height, i / 10))
    });
    let is_in = |x, y, areas: &[Area]| areas.iter().any(|a| a.holds(x, y));
    let seen = points.filter(|&(x, y)| is_in(x, y, screens) && !is_in(x, y, covers));
    seen.count() as u8
}

fn grab_window(x: &X, window: Window, excluded: &[String]) -> Result<Shot, Not> {
    let top = x.outermost(window).ok_or(Miss::Failed)?;
    let check = || {
        let facts = x.facts(top).ok_or(Miss::Failed)?;
        match judge(&facts, excluded) {
            Some(app) => Err(Not::Private(app)),
            None => Ok(()),
        }
    };
    let is_hidden = || {
        let state = x.numbers(window, "WM_STATE")?.first().copied();
        Some(state == Some(ICONIC) || !x.is_shown(top)?)
    };
    check()?;
    if is_hidden() != Some(false) {
        return Err(Miss::Hidden.into());
    }
    if x.answers(window, ANSWER_WAIT) != Some(true) {
        return Err(Miss::NotResponding.into());
    }

    let held = x.hold().ok_or(Miss::Failed)?;
    if x.keyboard_held() {
        return Err(Miss::Locked.into());
    }
    // A tab or page that became private in between, or a window that was minimized
    check()?;
    if is_hidden() != Some(false) {
        return Err(Miss::Hidden.into());
    }
    let area = x.area(top).ok_or(Miss::Failed)?;
    // A window gets the pixels that are on the screen where it grows, until it draws over them. So a private window
    // that lies over it stops the picture too.
    let above = || {
        let mut covers = Vec::new();
        let shown = x.shown().ok_or(Miss::Failed)?;
        for (other, there) in shown.into_iter().skip_while(|(other, _)| *other != top).skip(1) {
            if there.overlaps(&area) {
                let facts = x.facts(other).ok_or(Miss::Failed)?;
                if let Some(app) = judge(&facts, excluded).filter(|_| !facts.ours) {
                    return Err(Not::Private(app));
                }
            }
            covers.push(there);
        }
        Ok(covers)
    };
    let covers = above()?;
    let screens: Vec<Area> = x.monitors().ok_or(Miss::Failed)?.into_iter().map(|m| m.area).collect();
    let pixmap = x.conn.generate_id().map_err(|_| Miss::Failed)?;
    let named = x.conn.composite_name_window_pixmap(top, pixmap);
    named
        .ok()
        .and_then(|named| named.check().ok())
        .ok_or(Miss::Failed)?;
    let whole = Area { x: 0, y: 0, ..area };
    let pixels = x.read(pixmap, &whole);
    let _ = x.conn.free_pixmap(pixmap);
    let seen = Seen {
        read_ms: clock().total_ms,
        visible: Some(percent_visible(&area, &covers, &screens)),
        withheld: false,
    };
    // As for a screen: the title may follow what was drawn.
    drop(held);
    check()?;
    above()?;
    Ok(Shot {
        pixels: pixels.ok_or(Miss::Failed)?,
        width: area.width,
        height: area.height,
        seen,
    })
}

/// One picture of the target, or the reason there is none.
pub fn grab(target: &Target, excluded: &[String]) -> Grab {
    if session_locked() {
        return Grab::Miss(Miss::Locked);
    }
    if is_gone(target) {
        return Grab::Gone;
    }
    let (off, no_screens) = limits();
    let is_screen = matches!(target, Target::Screen { .. });
    let shot = match X::open() {
        Some(x) if off.is_none() && !(is_screen && no_screens.is_some()) => match target {
            Target::Screen { name } => grab_screen(&x, name, excluded),
            Target::Window { window, .. } => grab_window(&x, *window, excluded),
        },
        _ => Err(Miss::Failed.into()),
    };
    // It may have closed while it was being read.
    if is_gone(target) {
        return Grab::Gone;
    }
    if session_locked() {
        return Grab::Miss(Miss::Locked);
    }
    let encoded = shot.and_then(|shot| {
        let pixels = Pixels {
            bytes: &shot.pixels,
            stride: shot.width as usize * 4,
            width: shot.width.unsigned_abs(),
            height: shot.height.unsigned_abs(),
        };
        Ok(keep(&pixels, shot.seen)?)
    });
    encoded.unwrap_or_else(|not| match not {
        Not::Miss(reason) => Grab::Miss(reason),
        Not::Private(app) => Grab::Private(app),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(programs: &[&str], titles: &[&str]) -> Facts {
        Facts {
            programs: programs.iter().map(ToString::to_string).collect(),
            titles: titles.iter().map(ToString::to_string).collect(),
            ..Facts::default()
        }
    }

    #[test]
    fn browsers_are_known_by_what_linux_calls_them() {
        let private = |name: &str, title: &str| {
            let mut programs = Vec::new();
            add_names(&mut programs, Some(name));
            let facts = Facts {
                programs,
                titles: vec![title.to_string()],
                ..Facts::default()
            };
            judge(&facts, &[]).is_some()
        };
        for name in ["firefox-esr", "firefox-bin", "firefox.real", "Navigator-bin"] {
            let known = name.starts_with("firefox");
            assert_eq!(private(name, "Page — Private Browsing"), known, "{name}");
        }
        for name in ["microsoft-edge", "Microsoft-edge-beta"] {
            assert!(private(name, "Page - [InPrivate]"), "{name}");
        }
        assert!(private("google-chrome-stable", "Page (Incognito)"));
        assert!(!private("code", "incognito.md"));
    }

    #[test]
    fn a_window_without_a_name_or_of_notifications_is_never_in_a_picture() {
        let none: [String; 0] = [];
        assert_eq!(judge(&Facts::default(), &none).as_deref(), Some(UNNAMED));
        let unnamed = Facts {
            unnamed: true,
            ..facts(&["openbox"], &[])
        };
        assert_eq!(judge(&unnamed, &none).as_deref(), Some(UNNAMED));
        let notification = Facts {
            notification: true,
            ..facts(&["dunst"], &[])
        };
        assert_eq!(judge(&notification, &none).as_deref(), Some(NOTIFICATION));
        assert_eq!(judge(&facts(&["xterm"], &[]), &none), None);
        let excluded = ["XTerm".to_string()];
        assert!(judge(&facts(&["openbox", "xterm"], &[]), &excluded).is_some());
    }

    #[test]
    fn what_can_be_seen_leaves_out_what_is_covered_and_off_the_screen() {
        let area = |x, y, width, height| Area {
            x,
            y,
            width,
            height,
        };
        let screen = [area(0, 0, 1000, 1000)];
        let window = area(100, 100, 400, 400);
        assert_eq!(percent_visible(&window, &[], &screen), 100);
        assert_eq!(percent_visible(&window, &screen, &screen), 0);
        assert_eq!(percent_visible(&window, &[area(0, 0, 300, 600)], &screen), 50);
        assert!(!window.overlaps(&area(500, 100, 10, 10)));
        assert!(window.overlaps(&area(499, 499, 10, 10)));
    }
}

//! Whether the screen is locked, from logind and from the desktop's screen saver. Either saying yes is enough. Not
//! locked takes a screen saver saying no: some lock screens never set logind's `LockedHint`, so its no alone says nothing.

use std::time::{Duration, Instant};

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::OwnedValue;

use super::{dbus, session};

const RECONNECT: Duration = Duration::from_secs(30);

const SCREEN_SAVERS: [(&str, &str); 3] = [
    ("org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver"),
    ("org.freedesktop.ScreenSaver", "/ScreenSaver"),
    ("org.gnome.ScreenSaver", "/org/gnome/ScreenSaver"),
];

#[derive(Default)]
struct Buses {
    system: Option<Connection>,
    session: Option<Connection>,
    tried: Option<Instant>,
}

pub fn lock_probe() -> impl FnMut() -> Option<bool> {
    let mut buses = Buses::default();
    move || {
        if (buses.system.is_none() || buses.session.is_none()) && buses.tried.is_none_or(|at| at.elapsed() >= RECONNECT) {
            buses.tried = Some(Instant::now());
            buses.system = buses.system.take().or_else(|| Connection::system().ok());
            buses.session = buses.session.take().or_else(|| session::discover().and_then(|env| dbus::connect(&env).ok()));
        }
        combine(buses.system.as_ref().and_then(locked_hint), buses.session.as_ref().and_then(screen_saver))
    }
}

fn combine(hint: Option<bool>, saver: Option<bool>) -> Option<bool> {
    if hint == Some(true) || saver == Some(true) {
        return Some(true);
    }
    saver
}

/// Of the caller's session, or for a user service the user's graphical one.
fn locked_hint(system: &Connection) -> Option<bool> {
    let properties = Proxy::new(system, "org.freedesktop.login1", "/org/freedesktop/login1/session/auto", "org.freedesktop.DBus.Properties").ok()?;
    let value: OwnedValue = properties.call("Get", &("org.freedesktop.login1.Session", "LockedHint")).ok()?;
    bool::try_from(value).ok()
}

fn screen_saver(session: &Connection) -> Option<bool> {
    let mut answer = None;
    for (name, path) in SCREEN_SAVERS {
        let active = Proxy::new(session, name, path, name).ok().and_then(|p| p.call::<_, _, bool>("GetActive", &()).ok());
        if active == Some(true) {
            return Some(true);
        }
        answer = answer.or(active);
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_source_can_say_locked_and_logind_alone_cannot_say_unlocked() {
        assert_eq!(combine(Some(true), Some(false)), Some(true));
        assert_eq!(combine(None, Some(true)), Some(true));
        assert_eq!(combine(Some(false), Some(false)), Some(false));
        assert_eq!(combine(None, Some(false)), Some(false));
        assert_eq!(combine(Some(false), None), None);
        assert_eq!(combine(None, None), None);
    }
}

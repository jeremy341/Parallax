//! Whether the screen is locked, from logind and from the desktop's screen saver. Either saying yes is enough. Not
//! locked takes a screen saver saying no: some lock screens never set logind's `LockedHint`, so its no alone says nothing.

use std::time::{Duration, Instant};

use zbus::blocking::Connection;
use zbus::zvariant::OwnedValue;
use zbus::Message;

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

/// A connection the bus has closed answers nothing for good, so it is dropped and opened again.
fn alive(bus: Option<Connection>) -> Option<Connection> {
    bus.filter(|c| c.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus.Peer"), "Ping", &()).is_ok())
}

/// The answer to one question, never starting a service to get it.
fn ask<B: serde::Serialize + zbus::zvariant::DynamicType>(bus: &Connection, name: &str, path: &str, interface: &str, method: &str, body: &B) -> Option<Message> {
    let owner = bus.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "NameHasOwner", &(name,));
    if !owner.ok()?.body().deserialize::<bool>().ok()? {
        return None;
    }
    bus.call_method(Some(name), path, Some(interface), method, body).ok()
}

pub fn lock_probe() -> impl FnMut() -> Option<bool> {
    let mut buses = Buses::default();
    move || {
        let (hint, saver) = buses.answers();
        let due = buses.tried.is_none_or(|at| at.elapsed() >= RECONNECT);
        if (hint.is_some() && saver.is_some()) || !due {
            return combine(hint, saver);
        }
        buses.reconnect();
        let (hint, saver) = buses.answers();
        combine(hint, saver)
    }
}

impl Buses {
    fn answers(&self) -> (Option<bool>, Option<bool>) {
        (self.system.as_ref().and_then(locked_hint), self.session.as_ref().and_then(screen_saver))
    }

    fn reconnect(&mut self) {
        self.tried = Some(Instant::now());
        self.system = alive(self.system.take()).or_else(|| Connection::system().ok());
        self.session = alive(self.session.take()).or_else(|| session::discover().and_then(|env| dbus::connect(&env).ok()));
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
    let args = ("org.freedesktop.login1.Session", "LockedHint");
    let reply = ask(system, "org.freedesktop.login1", "/org/freedesktop/login1/session/auto", "org.freedesktop.DBus.Properties", "Get", &args)?;
    let value: OwnedValue = reply.body().deserialize().ok()?;
    bool::try_from(value).ok()
}

fn screen_saver(session: &Connection) -> Option<bool> {
    let mut answer = None;
    for (name, path) in SCREEN_SAVERS {
        let active = ask(session, name, path, name, "GetActive", &()).and_then(|r| r.body().deserialize::<bool>().ok());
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

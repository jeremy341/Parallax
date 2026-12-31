"""Stands in for logind on the system bus and for a screen saver on the session bus, as the files in /tmp/session say."""

import dbus
import dbus.bus
import dbus.mainloop.glib
import dbus.service
from gi.repository import GLib


def said(state):
    with open(f"/tmp/session/{state}") as file:
        return file.read().strip() == "1"


class Session(dbus.service.Object):
    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="ss", out_signature="v")
    def Get(self, interface, name):
        if said("logind_gone"):
            raise dbus.DBusException("No such session")
        return dbus.Boolean(said(str(name)), variant_level=1)


class Saver(dbus.service.Object):
    @dbus.service.method("org.freedesktop.ScreenSaver", out_signature="b")
    def GetActive(self):
        return said("saver")


dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
system = dbus.bus.BusConnection("unix:path=/tmp/system-bus")
session = dbus.SessionBus()
names = [
    dbus.service.BusName("org.freedesktop.login1", system),
    dbus.service.BusName("org.freedesktop.ScreenSaver", session),
]
objects = [
    Session(system, "/org/freedesktop/login1/session/auto"),
    Saver(session, "/org/freedesktop/ScreenSaver"),
]
GLib.MainLoop().run()

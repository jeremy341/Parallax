#!/bin/bash
# The recorder against a real X server, window manager, compositor, key store and buses. Only for a throwaway
# container: it starts an X server, buses and a keyring of its own. See README.md.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
[ -f /.dockerenv ] || { echo "Run this in a container." >&2; exit 1; }

export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq --no-install-recommends xvfb openbox picom x11-xserver-utils xterm xdotool i3lock dunst \
    libnotify-bin dbus dbus-x11 gnome-keyring python3-dbus python3-gi procps >/dev/null

export CARGO_TARGET_DIR=/tmp/target CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cargo build --manifest-path "$here/Cargo.toml" --locked -j 3 --bins --features untried-recorder
export WINDOW_BIN=$CARGO_TARGET_DIR/debug/window
checks=$CARGO_TARGET_DIR/debug/checks

export HOME=/tmp/home XDG_RUNTIME_DIR=/tmp/run XDG_SESSION_TYPE=x11 DISPLAY=:99 TCP_DISPLAY=127.0.0.1:99
mkdir -p "$HOME" "$XDG_RUNTIME_DIR" /tmp/session
chmod 700 "$XDG_RUNTIME_DIR"
echo 1 >/tmp/session/Active
for state in LockedHint saver saver_unsupported saver_broken logind_gone; do echo 0 >"/tmp/session/$state"; done

Xvfb :99 -screen 0 1600x900x24 -listen tcp -ac >/tmp/xvfb.log 2>&1 &
sleep 2
xrandr --setmonitor LEFT 800/200x900/200+0+0 screen
xrandr --setmonitor RIGHT 800/200x900/200+800+0 none
openbox >/tmp/openbox.log 2>&1 &
picom --backend xrender -b
sleep 1

# A system bus of its own, so that logind can be stood in for.
export DBUS_SYSTEM_BUS_ADDRESS=unix:path=/tmp/system-bus
dbus-daemon --session --address="$DBUS_SYSTEM_BUS_ADDRESS" --fork
eval "$(dbus-launch --sh-syntax)"
python3 "$here/session.py" >/tmp/session.log 2>&1 &
dunst >/tmp/dunst.log 2>&1 &
echo -n "a password" | gnome-keyring-daemon --unlock --components=secrets >/dev/null
sleep 2

# A file, because some checks run in a shell of their own.
rm -f /tmp/failed
check() {
    echo "== $1"
    "$checks" "$1" || { echo "FAILED: $1"; touch /tmp/failed; }
}

echo "== the key store"
check a_key_is_made_only_when_asked_for
check the_key_is_the_same_in_the_next_process
# Another bus with no key store on it
(eval "$(dbus-launch --sh-syntax)" && WANT="No key store" MAKE=1 check a_key_is_refused)
# A keyring that is locked, asked without the user: a new daemon that was given no password
pkill -f gnome-keyring-daemon && sleep 1
(eval "$(dbus-launch --sh-syntax)" && gnome-keyring-daemon --start --components=secrets >/dev/null &&
    sleep 1 && WANT="locked" check a_key_is_refused)
# A keyring without a password
(export HOME=/tmp/open-home && mkdir -p "$HOME" && eval "$(dbus-launch --sh-syntax)" &&
    echo -n "" | gnome-keyring-daemon --unlock --components=secrets >/dev/null &&
    sleep 1 && WANT="no password" MAKE=1 check a_key_is_refused)
pkill -f gnome-keyring-daemon || true
sleep 1
echo -n "a password" | gnome-keyring-daemon --unlock --components=secrets >/dev/null
sleep 1

for name in $("$checks" | grep -v '_key_'); do
    check "$name"
done
[ ! -e /tmp/failed ] && echo "ALL CHECKS PASSED" || { echo "SOME CHECKS FAILED"; exit 1; }

# The recorder outside Windows

A crate that holds the recorder's own files (`src-tauri/src/recorder`) without the app around them.

## Linux, against a real X server

In a throwaway container, from the repository root. The repository is mounted read-only and everything built stays in
the container, which is removed afterwards. Check that the disk has 8 GB free first.

```sh
docker run --rm -v "$PWD:/src:ro" rust:1-slim-bookworm bash /src/apps/desktop/tests/linux-recorder/run.sh
docker run --rm -v "$PWD:/src:ro" rust:1-slim-bookworm bash /src/apps/desktop/tests/linux-recorder/check-desktop.sh
```

On Windows with Git Bash, put `MSYS_NO_PATHCONV=1` in front and use `$(pwd -W)` for `$PWD`.

`run.sh` starts Xvfb with two monitors, openbox, picom, dunst, a GNOME keyring on a D-Bus of its own and a stand-in
for logind and the screen saver (`session.py`), then runs the checks of `src/checks.rs`, one process each. The last
line is `ALL CHECKS PASSED`. The line that starts with `LEFTOVER` is a measurement, not a check: what a window that
never draws keeps after a private window lay over it.

`check-desktop.sh` builds the whole desktop crate for Linux and runs its tests.

## macOS, type check only

This says that the code compiles. It does not say that it works: nothing of it has run on a Mac.

```sh
rustup target add aarch64-apple-darwin
cargo check --manifest-path apps/desktop/tests/linux-recorder/Cargo.toml --locked --target aarch64-apple-darwin
```

The same with `--features untried-recorder`, the switch without which recording cannot be started on Linux or macOS.

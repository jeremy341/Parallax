# Parallax desktop app

A Tauri 2 and SvelteKit shell around the Parallax daemon.

- The [desktop workflow](../../.github/workflows/desktop.yml) builds the Windows installer and attaches it to each
  release. The installer is not code signed, so Windows warns before running it. No macOS or Linux build is published.
- The app updates itself on Windows. Shortly after starting, and every six hours, it reads `latest.json` from GitHub's
  latest release, downloads a newer installer and checks its signature against the key in `tauri.conf.json`. It installs
  it while no window is open and nothing is being recorded, or when asked to in Settings. Development builds and builds
  without a key never do. The key is made once with `scripts/updater-key.ps1`.
- Today, Projects, Trends, Languages & Tools, Habits, Prompts and Settings → Tools show what the installed tracker
  counted on this computer, and say so. The app is not connected to the account yet: Computers and the account parts
  of Settings are labelled sample data, as is everything in a plain browser. Daemon status is live. The screen recorder
  is real: a replay buffer of the last minutes that stays on this computer. It works on Windows; for Linux on X11 and
  for macOS it is written, never run and cannot be turned on, and on Wayland it is not offered. Pictures leave the
  computer only if the user turns on checks and sends them.
- Seams between the Rust side and the frontend are in [CONTRACT.md](CONTRACT.md). Looks are in [DESIGN.md](DESIGN.md).

## Systems

- **macOS 12 or later** (`bundle.macOS.minimumSystemVersion`, the same floor as the tracker). The frontend needs a
  Monterey that has had its updates: it uses web features from Safari 15.4 on, and the explanation popovers need
  Safari 17. Not tried on a macOS 12 machine.
- **Windows 10 or later.** The installer carries the small WebView2 bootstrapper and fetches the runtime only where it
  is missing, which needs a connection. For a machine that is offline and has no WebView2, set
  `bundle.windows.webviewInstallMode.type` to `offlineInstaller` for that build; it adds well over 100 MB.
- **Linux:** build the bundles on Ubuntu 22.04. A bundle needs at least the glibc it was built against, and 22.04 is
  the oldest release with the `webkit2gtk-4.1` packages Tauri uses. With NVIDIA's driver or in a virtual machine the
  app sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` against blank windows, unless that variable is already set. Not tried on
  such a machine.

## Run

```
npm ci
npm run dev          # frontend only, port 1420
npm run tauri dev    # the desktop window
npm run check        # svelte-check
cargo test           # in src-tauri/
```

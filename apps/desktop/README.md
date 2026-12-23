# Parallax desktop app

A Tauri 2 and SvelteKit shell around the Parallax daemon.

- No workflow in this repository builds or publishes the desktop app. Tauri bundling is enabled for local builds, but
  the app has no configured updater.
- It runs on labelled sample data by default. Daemon status is live. The screen recorder is real: a replay
  buffer of the last minutes, Windows only, that keeps everything on this computer.
- Seams between the Rust side and the frontend are in [CONTRACT.md](CONTRACT.md). Looks are in [DESIGN.md](DESIGN.md).

```
npm ci
npm run dev          # frontend only, port 1420
npm run tauri dev    # the desktop window
npm run check        # svelte-check
cargo test           # in src-tauri/
```

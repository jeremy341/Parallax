# Parallax desktop app

A Tauri 2 and SvelteKit shell around the Parallax daemon. It is unfinished and is not released.

- No workflow builds, signs or publishes it, and it has no updater. Nothing here ships to users until a release
  workflow is added on purpose.
- It runs on labelled sample data by default. Daemon status is live. The Recording page is a plan only.
- Seams between the Rust side and the frontend are in [CONTRACT.md](CONTRACT.md). Looks are in [DESIGN.md](DESIGN.md).

```
npm ci
npm run dev          # frontend only, port 1420
npm run tauri dev    # the desktop window
npm run check        # svelte-check
cargo test           # in src-tauri/
```

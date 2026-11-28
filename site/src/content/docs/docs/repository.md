---
title: "Repository layout"
description: "Where things are."
---

| Path | Contains |
| --- | --- |
| `tracker/crates/core` | Events, counting rules, agent log readers, the struggle prototype |
| `tracker/crates/agent` | `parallaxd`, the background program |
| `tracker/crates/cli` | `parallax`, the command line |
| `tracker/crates/release` | Signing release builds |
| `tracker/crates/sim` | Simulated users for testing the rules |
| `tracker/crates/server` | The web server, which uses PostgreSQL |
| `tracker/deploy` | Docker Compose setup for self-hosting and a Nest deployment runbook under `tracker/deploy/nest` |
| `tracker/extension` | The browser extension, not published |
| `tracker/packaging` | Install scripts and the GNOME Shell extension |
| `site/` | The Astro landing page, docs, and signed-in dashboard |
| `upstream-reference` | An untouched copy of the upstream code. Do not edit it |
| `FEATURES.md` | A feature inventory and upstream comparison |
| `KAIROS_AUDIT.md` | Problems found in the upstream code |

The active Rust workspace is `tracker/`. The server in `tracker/crates/server` handles Hack Club sign-in, device pairing, activity uploads, the dashboard API, profiles, the leaderboard, and role-gated administration. `upstream-reference/` is kept for comparison, not built as part of Parallax.

## Tests

```sh
cd tracker
cargo test --workspace
```

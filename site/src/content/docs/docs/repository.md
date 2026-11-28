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
| `tracker/deploy` | Docker Compose configuration for a self-hosted server |
| `tracker/extension` | The browser extension, not published |
| `tracker/packaging` | Install scripts and the GNOME Shell extension |
| `site` | This website and these docs |
| `upstream-reference` | An untouched copy of the upstream code. Do not edit it |
| `FEATURES.md` | A list of every feature, including the removed server |
| `KAIROS_AUDIT.md` | Problems found in the upstream code |

The upstream web server has been restored here (see `tracker/crates/server`).

## Tests

```sh
cd tracker
cargo test --workspace
```

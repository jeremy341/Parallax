---
title: "Repository layout"
description: "Where things are."
---

| Path | Contains |
| --- | --- |
| `parallax-kairos/crates/core` | Events, counting rules, agent log readers, the struggle prototype |
| `parallax-kairos/crates/agent` | `parallaxd`, the background program |
| `parallax-kairos/crates/cli` | `parallax`, the command line |
| `parallax-kairos/crates/release` | Signing release builds |
| `parallax-kairos/crates/sim` | Simulated users for testing the rules |
| `parallax-kairos/crates/server` | The server from Kairos, restored. It needs Postgres and has not been run yet |
| `parallax-kairos/extension` | The browser extension, not published |
| `parallax-kairos/packaging` | Install scripts and the GNOME Shell extension |
| `site` | This website and these docs |
| `kairos` | An untouched copy of the upstream code. Do not edit it |
| `FEATURES.md` | A list of every feature, including the removed server |
| `KAIROS_AUDIT.md` | Problems found in the upstream code |

The web server that Kairos used has been removed.

## Tests

```sh
cd parallax-kairos
cargo test --workspace
```

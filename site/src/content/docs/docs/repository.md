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
| `parallax-kairos/crates/server` | Axum/PostgreSQL accounts, ingestion, history, consented review and accepted-record ledger |
| `parallax-kairos/extension` | The browser extension, not published |
| `parallax-kairos/packaging` | Install scripts and the GNOME Shell extension |
| `site` | Astro site, React dashboard and these docs |
| `kairos` | An untouched copy of the upstream code. Do not edit it |
| `plan.md` | Complete scope, acceptance criteria, progress and external evidence gates |
| `.github/workflows` | Active CI and test-signed client packaging |
| `deploy`, `scripts`, `docs` | Deployment, load/recovery tools, adapter and pilot/release guides |
| `FEATURES.md` | Earlier feature inventory; verify current behavior in code and tests |
| `KAIROS_AUDIT.md` | Problems found in the upstream code |

The active server and frontend are deployed together on one browser origin. The `kairos/` tree preserves upstream provenance; develop in `parallax-kairos/`.

## Tests

```sh
cd parallax-kairos
cargo test --locked --workspace
```

Set `PARALLAX_TEST_DATABASE_URL` to a disposable PostgreSQL database first; server integration tests require it. Follow `docs/development.md` for frontend and operational checks.

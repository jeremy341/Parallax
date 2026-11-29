# Parallax

[Official website](https://parallax.dino.icu/) · [Documentation](https://parallax.dino.icu/docs/) · [Install](https://parallax.dino.icu/install)

Parallax is a local-first project time tracker. It counts observed input in work windows and reports agent runtime separately. The V10 time-tracking rule also includes a temporary, capped estimate for reading and thinking from evidence such as completed replies, agent-edited Markdown, and answered questions. Review flags never award time or imply fraud. Screen recording is not part of the current pilot.

See [how time is counted](site/src/content/docs/docs/counting-rule.md) and [privacy and browser context](site/src/content/docs/docs/privacy.md). In dashboard **Settings → Time tracking**, preview V8, V9, or V10 for a synced day without changing stored totals.

## Project plan and agent context

See the [Parallax Space mirror](docs/parallax-space/README.md) for current decisions, all ten phases, and the Space/repo sync rule. Coding agents can start with [AGENTS.md](AGENTS.md).

## Install

Check the [official install page](https://parallax.dino.icu/install) for release availability. The commands are hosted, but installing requires a published release for your platform. If the site shows **Downloads unavailable**, use the source build below.

**Windows (PowerShell)**

```powershell
irm https://parallax.dino.icu/install.ps1 | iex
```

**macOS and Linux**

```sh
curl -fsSL https://parallax.dino.icu/install.sh | sh
```

See the [installation docs](https://parallax.dino.icu/docs/install/) for account linking, installer behavior, and uninstalling.

## Build from source on Windows

From the repository root, build and start the tracker in local mode:

```powershell
cd tracker
cargo build --locked --release -p parallax-cli -p parallax-agent
Start-Process -FilePath .\target\release\parallaxd.exe -ArgumentList '--local' -WindowStyle Hidden
.\target\release\parallax.exe status
```

Work in a project, then run `.\target\release\parallax.exe report` or `.\target\release\parallax.exe verify` from `tracker/`. Use `pause 30m` and `resume` with the same executable to control tracking. To stop the daemon, choose **Quit Parallax** from its tray menu.

`tracker/` contains the active Rust workspace. `upstream-reference/` is the pinned upstream source snapshot. See the [tracker README](tracker/README.md) for setup and [the notice](tracker/NOTICE.md) for upstream attribution.


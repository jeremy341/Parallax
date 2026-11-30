# Parallax

[Website](https://parallax.dino.icu/) · [Install](https://parallax.dino.icu/docs/install/) · [Dashboard](https://parallax.dino.icu/app/) · [Docs](https://parallax.dino.icu/docs/)

Parallax tracks time you spend working on a project, even when a coding agent is running alongside you. A local tracker records evidence such as keyboard or mouse activity in a foreground work window. The dashboard separates your counted work from agent runtime and shows why a period counted. The tracker itself does not use a model or inference service.

## Dashboard preview

[![Parallax Today dashboard with sample data, the rounded sidebar, and the three-lane activity timeline](docs/assets/dashboard-sample.png)](https://parallax.dino.icu/app/?demo=1)

[Explore the sample dashboard](https://parallax.dino.icu/app/?demo=1) or open the [Leaderboard](https://parallax.dino.icu/app/leaderboard/) from the sidebar after signing in. The leaderboard only lists eligible public profiles.

## Get started

1. Check the [install guide](https://parallax.dino.icu/docs/install/) for a signed release for your system. If downloads are unavailable, [build from source](https://parallax.dino.icu/docs/build-from-source/).
2. Work in an editor or terminal. Run `parallax status` to check the tracker, then `parallax report` for a local report.
3. To use the web dashboard, link the computer with `parallax login --server https://parallax.dino.icu` and sign in with the same Hack Club account. Signing into the dashboard alone does not install a tracker or import Hackatime hours.

**Windows (PowerShell):**

```powershell
irm https://parallax.dino.icu/install.ps1 | iex
```

**macOS and Linux:**

```sh
curl -fsSL https://parallax.dino.icu/install.sh | sh
```

The [installation guide](https://parallax.dino.icu/docs/install/) explains what the installer changes, how it handles existing WakaTime settings, and how to uninstall.

## What counts

V10 counts observed input in eligible work windows and project-linked manual editor heartbeats without counting overlap twice. It can also count short pauses between observed inputs and make a capped estimate of quiet reading or thinking when supported by specific evidence. Agent runtime by itself adds no human time. A review flag does not add credit or imply fraud.

Open **Activity timeline** on the [Today page](https://parallax.dino.icu/app/) to inspect human work, AI-assisted work, and agent runtime on one clock. Expand **Show tracking evidence** to see raw input. In [**Settings → Time tracking**](https://parallax.dino.icu/app/settings/#tracking), replay a synced day using V8, V9 or V10 without changing your saved totals. See [the counting rule](https://parallax.dino.icu/docs/counting-rule/) for evidence, caps and known gaps.

## Keep the log on your computer

Run the daemon with `--local` if you do not want to link an account. Local mode skips sync, editor setup and agent history imports. Use `parallax pause 30m` and `parallax resume` to control tracking, or `parallax exclude <folder>` to keep future activity in a folder out of the log.

The log can include project names, relative paths and activity times. It does not include actual keys, code, full prompts or replies, screenshots or recordings. Experimental documentation-tab context is not part of the standard install. In development builds it is off by default and shares a coarse category rather than the URL or page text. See [what is recorded and where it goes](https://parallax.dino.icu/docs/privacy/). Screen recording is not part of the current pilot.

## Build the tracker on Windows

From the repository root, with Rust installed:

```powershell
cd tracker
cargo build --locked --release -p parallax-cli -p parallax-agent
Start-Process -FilePath .\target\release\parallaxd.exe -ArgumentList '--local' -WindowStyle Hidden
.\target\release\parallax.exe status
.\target\release\parallax.exe report
```

Use the daemon's **Quit Parallax** tray action to stop it. See [the tracker README](tracker/README.md) for the workspace and self-host setup.

## Repository and credits

- `tracker/` is the active Rust workspace; `site/` contains the site and web dashboard. `upstream-reference/` is a pinned reference, not a second active tracker.
- The [Parallax Space mirror](docs/parallax-space/README.md) contains the current decisions, phase checklist and limitations. Read [AGENTS.md](AGENTS.md) before changing project behavior. At a phase checkpoint or an agreed plan change, [update the Space and repository together](docs/parallax-space/implementation.md#keep-the-space-and-repository-in-sync).
- Parallax is derived from [Hack Club's Kairos](https://github.com/hackclub/kairos). See the [upstream notice](tracker/NOTICE.md) and [AGPL-3.0 tracker license](tracker/LICENSE). The documentation layout takes inspiration from [Hack Club's Orchard docs](https://docs.orchard.hackclub.com/); see [credits](site/src/content/docs/docs/credits.md).

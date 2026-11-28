---
title: "First look"
description: "Commands that only read a log, and where the log lives."
---

`report` and `verify` only read your log. They are the safest way to see what the tracker produces. The examples assume that `parallax` is on your `PATH`; if it is not, use the full path to the program.

## Where the log lives

| System | Folder |
| --- | --- |
| Windows | `%LOCALAPPDATA%\Parallax` |
| macOS | `~/Library/Application Support/Parallax` |
| Linux | `~/.local/share/parallax` |

There is one file per day, named `events-YYYY-MM-DD.jsonl`. Set `PARALLAX_DIR` to make the programs use another folder, for example a copy of your log.

## Report a day

```sh
parallax report --date 2026-11-25 --rule v8
```

This is the top of a historical V8 report from the author's log:

```text
Parallax report for 2026-11-25 (rule credit_v8)
Human active time  1h 49m 47s
  typing           0h 43m 40s
  reading/thinking 0h 39m 39s
  editing          0h 05m 41s
  terminal         0h 00m 00s
  testing          0h 00m 02s
  docs             0h 00m 00s
  web agent        0h 00m 00s
  bridging time    0h 11m 19s
  trips            0h 09m 26s
Agent runtime      5h 50m 28s
```

The report then lists hours by project. "Human active time" is the name the rule gives its result. It is an estimate made by that rule, not a measurement of attention. Typing and reading in particular are [worked out from word counts](/docs/counting-rule/).

## Check the log

```sh
parallax verify --date 2026-11-25
```

```text
ok: 14633 events in 1 file(s), chain intact
```

See [The event log](/docs/event-log/#the-hash-chain) for what this check can and cannot show.

## See your data online

For the [dashboard](/app/), connect and approve your computer using [the install guide](/docs/install/#connect-your-computer). A dashboard sign-in by itself does not send activity from your computer.

- **Today** shows the total credited by the counting rule and breaks it down by activity and project. Choose **See when** to inspect individual intervals. Agent runtime can overlap your credited time, so it is shown separately, not added. Unobserved time is not a measured total.
- **Insights** includes trends, habits, languages and tools, and prompts. **Compare trackers** accepts supported exports in your browser. Comparison totals are not added to Parallax time, streaks, or leaderboards.
- **Projects** lets you archive a project and restore it later without deleting its tracked time or changing its public visibility. You can set a private Git repository link on the project page; links inferred by the tracker are marked as suggested.


## Start local tracking

Run `parallaxd --local` to track activity using the desktop backends. This mode skips account sync, editor integrations, the browser extension, historical agent-log imports, and automatic updates.

From the tracker directory on Windows:

```powershell
Start-Process -FilePath .\target\release\parallaxd.exe -ArgumentList '--local' -WindowStyle Hidden
.\target\release\parallax.exe status
```

Use `parallax pause 30m` and `parallax resume` to control tracking. Choose **Quit Parallax** from the tray menu to stop it.

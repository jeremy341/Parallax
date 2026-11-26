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
parallax report --date 2026-11-25
```

This is the top of a real report from the author's log:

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

## Start recording

Running `parallaxd` starts the background program, which begins recording. This has not been tested end to end with the renamed build.

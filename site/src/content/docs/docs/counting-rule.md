---
title: "The counting rule"
description: "credit_v10 counts observed foreground interactions; the older Kairos-derived rules remain replayable."
---

## Current policy: `credit_v10`

Parallax V10 counts **observed, foreground project interaction** using the one-bit-per-second keyboard-or-mouse presence masks collected by the local tracker. These masks show whether *any* input happened in that second; they **do not identify actual words typed**, the input device, attention, or productive struggle.

- A second with a valid input bit and a recognized foreground editor, terminal, testing window, agent app or documentation window can count **at most once**.
- An agent running, generating text, editing files or sending a reply never creates human time by itself.
- A screenshot, heartbeat, prompt word count, model label or window title does not create additional seconds.
- Unknown windows and absent/malformed input masks do not create automatic counted seconds. This can **undercount** keyboard-free reading, planning, thinking, accessibility workflows and unsupported sensors. Missing evidence is not proof of inactivity.
- Windows and project attribution use existing focus information and editor heartbeats where available; parallel devices are de-duplicated by the server.
- Pausing or switching tracking off excludes that interval. A tracking-off pause is not lifted by the previous 25-hour context cap.
- V10 does **not** bridge silent gaps or award typing/reading time based on words.

The new `interaction` class means a second of keyboard-or-pointer activity while an agent-facing window was in front. It is **not** a measured WPM or a claim that the person was continuously thinking. Quiet work needs additional evidence and review; the first V10 total is intentionally conservative, not a universal definition of productive effort.

### Why we changed the legacy rule

`credit_v9` estimates time from prompt word counts assuming **35 WPM typing**, **230 WPM reading**, two minutes of thinking allowance and other heuristic budgets. It rejects prompts under three whitespace-delimited words, limits long/pasted prompt typing credit, and joins some three-minute gaps. Those assumptions cannot distinguish honest slow work, CJK text without spaces, idle mouse nudges or serious silent research. They are preserved **only for historical reproduction and side-by-side comparison**, not inside V10.

Legacy calculations remain selectable:

```sh
parallax report --date 2026-11-25 --rule v9
parallax report --date 2026-11-25 --rule v8
parallax report --date 2026-11-25 --rule v10 --json --spans
```

Other available historical rules are `v1`, `v3`, `v4`, `v5`, `v6` and `v7`. Some legacy versions support `--tune KEY=VALUE`; tuning those old assumptions does not turn them into observed data.

:::caution
V10 is a **new policy**, not proof that the number is objectively accurate. It may report **less** than V9, especially for silent reading. If you use a program that accepts hours, check the program's evidence policy; Parallax's automatically counted seconds are not independently accepted hours. Keep both versions visible during calibration rather than silently rewriting old reports.
:::

## Other important distinctions

The presence signal combines keyboard and mouse activity, so it cannot calculate measured personal WPM. Direct editor transaction rates would require an explicit, privacy-preserving integration and should be **diagnostic only**, never a time multiplier.

Hackatime uses heartbeat-derived duration, not the same interval union. Forwarding original editor heartbeats preserves compatibility but does not guarantee its totals match Parallax's canonical time. No artificial heartbeat timestamps are added to make totals agree.

Read [Known limitations](/docs/limitations/) and [Privacy](/docs/privacy/).

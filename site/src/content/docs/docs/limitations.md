---
title: "Known limitations"
description: "What Parallax observes, what it infers, and what remains unmeasured."
---

## Current counting rule (V11)

| Limitation | Consequence |
| --- | --- |
| Keyboard and mouse are combined | The input mask says someone interacted, not whether they typed, clicked, scrolled, or moved the pointer. No real WPM can be derived. |
| One-second resolution | A single input marks one second. The rule still treats the minute around it as time at the computer, and can join a gap of up to three minutes between two active stretches. Neither proves continuous work. |
| Fixed speeds | Typing counts at 35 words per minute and reading at 230 plus two minutes to think. Real speeds differ, so both can be too high or too low. |
| Words split by spaces | Prompts under three words earn nothing, so languages written without spaces are undercounted. |
| Quiet work | Reading counts only for a reply the log names, in a window that fits it. Planning, thinking and reading elsewhere are missed. That is **unknown/unsupported**, not proof of absence or fraud. |
| Input in agent windows | Input beyond what the prompt and reply explain is not counted, such as scrolling back through a long session. V10 counted it. |
| Missing input backend | Without an input mask, V11 takes the whole minute as active, as Kairos does. V10 did not. |
| Agent attribution | Tool logs and window focus can be stale, incomplete or mismatched across projects. Model labels and actor origins are observations, not cryptographic proof. |
| Agents that never report an end | If an agent crashes or its log never says it finished, the rule takes it as working for up to four hours. Until then your editing in that project counts only within two minutes of your own edits and saves. |
| Foreground only | Background videos/music and second monitors may not tell us what someone is concentrating on. |
| Browser context | The extension reports localhost testing by default. Optional [documentation context](/docs/privacy/#optional-documentation-context) is off by default and reports only the coarse docs class. Detailed browsing history, complete URLs and page titles are not collected. |
| Cross-device clocks | Deduplication keeps totals bounded, but badly wrong local clocks can make attribution uncertain. |
| External tracking | Hackatime applies its own heartbeat time calculation; its displayed duration can differ. |

V11 follows Kairos so the two trackers agree on the same activity. That makes its totals comparable, not proven accurate: it has not been calibrated against real people.

## Earlier rules

Use the read-only [Settings comparison](/app/settings/#tracking) for one day of synced activity. Older rules are also available locally with `--rule v10`, `--rule v9` or `--rule v8` for reproducible comparisons. V10 counts each second with input in a recognized window instead of estimating from word counts. V9 and V8 share V11's fixed speeds, and also count terminal time while you only watch an agent work. A report under an older rule keeps giving the same result.

## Product and rollout

- The website and setup scripts are hosted. Native installers require trustworthy signing and physical device testing. See [current availability](/docs/install/).
- Some charts depend on fields the server does not yet send; the UI marks these **Not reported**, not zero. The [demo](/app/?demo=1) uses sample data.
- The tracker has Windows/macOS/Linux backends, but backend presence and build success do not prove real-device coverage. The browser extension is not published.
- Checks on a [submission](/docs/submissions/) are fixed rules that can flag honest work, and they cannot tell software-made input from a keyboard. A person decides.
- A new recorded-evidence submission policy, opt-in richer browser telemetry, an independent-review range ledger, and recording itself are separate milestones. The counting rule alone does not supply those.

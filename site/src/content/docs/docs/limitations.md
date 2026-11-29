---
title: "Known limitations"
description: "What Parallax observes, what it infers, and what remains unmeasured."
---

## Current counting rule (V10)

| Limitation | Consequence |
| --- | --- |
| Keyboard and mouse are combined | The input mask says someone interacted, not whether they typed, clicked, scrolled, or moved the pointer. No real WPM can be derived. |
| One-second resolution | A single input in a second supports at most that second of observed interaction; it does not prove continuous work for the next 30–180 seconds. |
| Quiet work | Bounded estimates require corroboration plus interaction anchors. Entirely unobserved reading, thinking and planning can still be missed. That is **unknown/unsupported**, not proof of absence or fraud. |
| Missing input backend | An unreported input mask does not justify assuming a whole minute of activity. Older rules do make that inference. |
| Agent attribution | Tool logs and window focus can be stale, incomplete or mismatched across projects. Model labels and actor origins are observations, not cryptographic proof. |
| Foreground only | Background videos/music and second monitors may not tell us what someone is concentrating on. |
| Browser context | The extension reports localhost testing by default. Optional [documentation context](/docs/privacy/#optional-documentation-context) is off by default and reports only the coarse docs class. Detailed browsing history, complete URLs and page titles are not collected. |
| Cross-device clocks | Deduplication keeps totals bounded, but badly wrong local clocks can make attribution uncertain. |
| External tracking | Hackatime applies its own heartbeat time calculation; its displayed duration can differ. |

V10 removes fixed words-per-minute duration calculations and general 180-second gap bridging. Coarse reply length can cap an evidence-backed reading estimate but cannot create time on its own. It therefore avoids certain **overcounting** behaviors at the cost of **undercounting genuine hands-off work**. It has not been calibrated against real people yet.

## Historical V9 and earlier

Use the read-only [Settings comparison](/app/settings/#tracking) for one day of synced activity. Old rules are also available locally with `--rule v9` or `--rule v8` for reproducible comparisons. Their known issues include fixed 35/230 WPM assumptions, a three-word prompt minimum that disadvantages unspaced languages, pasted-prompt budgets, mouse-as-typing presence, joined three-minute gaps, and missing silent reading. The new rule does not silently rewrite a V9 report if you explicitly request V9.

## Product and rollout

- The website and setup scripts are hosted. Native installers require trustworthy signing and physical device testing. See [current availability](https://parallax.dino.icu/install).
- Some charts depend on fields the server does not yet send; the UI marks these **Not reported**, not zero. The [demo](/app/?demo=1) uses sample data.
- The tracker has Windows/macOS/Linux backends, but backend presence and build success do not prove real-device coverage. The browser extension is not published.
- A new recorded-evidence submission policy, opt-in richer browser telemetry, an independent-review range ledger, and recording itself are separate milestones. V10 alone does not supply those.

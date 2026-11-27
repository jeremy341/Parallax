---
title: "What is Parallax"
description: "A passive time tracker for building with AI agents."
---

Parallax is a time tracker for people who build with AI agents. It runs in the background, writes what it saw to a log on your computer, and applies a written rule to that log to turn it into time.

The idea behind the name is two views of the same hour: what your agent did, and what you did. When you look at both, you can see where they agree and where they don't.

:::caution[Early build]
The repository contains the desktop tracker, a PostgreSQL-backed service, installation code and the web dashboard. A verified public service and signed release are separate release gates; build from source or use an operator-provided tested release. A passing test suite is not evidence of real-world timing accuracy.
:::

## How it works

1. A background program, `parallaxd`, notes what kind of window is in front, which seconds had keyboard or mouse input, and what your agents' own logs say about prompts and replies.
2. It writes each of these as one line in a daily log file. Every line carries the hash of the one before it.
3. The `parallax` command and central service apply the versioned counting rule, currently `credit_v8`. The service reconciles overlapping devices and supplies the dashboard with recorded history.
4. The dashboard separates human-only work, human/agent overlap, unattended agent runtime and unknown recorded coverage. A review packet is shared only after its owner previews and submits it.

## What it does not do

- It does not use an AI model to judge your work.
- It cannot tell whether you were thinking, learning, or paying attention.
- Unknown is a gap inside recorded coverage, not every hour when your computer was off. It does not turn unobserved time into credit.
- It does not independently verify productive struggle or bounty eligibility. Those require real sessions and external review.

## Where the code comes from

The tracker is built on [Kairos](/docs/credits/). Both are licensed AGPL-3.0.

## Next

- [Build from source](/docs/build-from-source/)
- [The counting rule](/docs/counting-rule/)
- [Known limitations](/docs/limitations/)

---
title: "What is Parallax"
description: "A passive time tracker for building with AI agents."
---

Parallax is a time tracker for people who build with AI agents. It runs in the background, writes what it saw to a log on your computer, and applies a written rule to that log to turn it into time.

The idea behind the name is two views of the same hour: what your agent did, and what you did. When you look at both, you can see where they agree and where they don't.

Use the command line to read your tracking log locally, or link your computer to see its activity in the [hosted dashboard](/app/). Check the [install guide](/docs/install/) for one-line setup and signed-release availability.

## How it works

1. A background program, `parallaxd`, notes what kind of window is in front, which seconds had keyboard or mouse input, and what your agents' own logs say about prompts and replies.
2. It writes each of these as one line in a daily log file. Every line carries the hash of the one before it.
3. The `parallax` command reads the log and applies the current counting rule, called `parallax_1`, to this computer's log.
4. If you link your computer, the tracker syncs activity to your account. The server counts all your computers together, and the dashboard shows counted time and agent runtime separately.

## What it does not do

- It does not use an AI model to judge your work.
- It cannot tell whether you were thinking, learning, or paying attention.
- The counting rule estimates typing and reading from word counts. It cannot infer unobserved work reliably.

## Where the code comes from

Parallax is open source under AGPL-3.0. See [credits and licence](/docs/credits/) for source and attribution.

## Next

- [Install and connect your computer](/docs/install/)
- [Build from source](/docs/build-from-source/)
- [The counting rule](/docs/counting-rule/)
- [Known limitations](/docs/limitations/)

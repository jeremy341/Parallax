---
title: "What is Parallax"
description: "A passive time tracker for building with AI agents."
---

Parallax is a time tracker for people who build with AI agents. It runs in the background, writes what it saw to a log on your computer, and applies a written rule to that log to turn it into time.

The idea behind the name is two views of the same hour: what your agent did, and what you did. When you look at both, you can see where they agree and where they don't.

:::caution[Early build]
There is no installer, no hosted service and no app window. The tracker is built from source and read from the command line. The renamed copy has been compiled on Windows, but it has not been run from start to finish.
:::

## How it works

1. A background program, `parallaxd`, notes what kind of window is in front, which seconds had keyboard or mouse input, and what your agents' own logs say about prompts and replies.
2. It writes each of these as one line in a daily log file. Every line carries the hash of the one before it.
3. The `parallax` command reads the log and applies the current counting rule, called `credit_v8`.

## What it does not do

- It does not use an AI model to judge your work.
- It cannot tell whether you were thinking, learning, or paying attention.
- It does not report a range or an amount of unknown time yet. That is a goal, not a feature.

## Where the code comes from

The tracker is built on [Kairos](/docs/credits/). Both are licensed AGPL-3.0.

## Next

- [Build from source](/docs/build-from-source/)
- [The counting rule](/docs/counting-rule/)
- [Known limitations](/docs/limitations/)

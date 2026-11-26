---
title: "Exclude and pause"
description: "Keep folders out of the log, or stop for a while."
---

## Exclude a folder

Run this inside the folder, or give a path:

```sh
parallax exclude
parallax exclude ./client-work
```

From then on, Parallax records nothing from that folder: no prompts, edits, commits, file names or time spent there. **What it recorded before stays in the log.**

```sh
parallax exclude --list
parallax exclude --remove ./client-work
```

Time spent in a folder while it was excluded stays unrecorded after you remove it from the list.

## Pause

```sh
parallax pause
parallax pause 1h
parallax pause tomorrow
parallax resume
```

With no value, the pause lasts 30 minutes. You can give minutes or hours, such as `45m` or `3h`, or `tomorrow`. A pause lasts at most 25 hours in the counting rule. These commands talk to the background program, so `parallaxd` must be running.

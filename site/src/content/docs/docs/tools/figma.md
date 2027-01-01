---
title: "Figma"
description: "Parallax counts no time from Figma today."
---

**We have not tried this ourselves.** This page comes from the plugin's own instructions and source, and from Parallax's code.

**Parallax counts no time from Figma today.** It runs in a browser or its own app, neither counts as an editor, and a design is not a file on your computer that belongs to a project. You don't need a plugin for Parallax. Install one if you want Figma on Hackatime, or to keep a record in Parallax that adds no time.

## Install

[Hackatime's Figma guide](https://hackatime.hackclub.com/docs/editors/figma) uses the browser extension [WakaTime for Figma](https://github.com/SkyfallWasTaken/figma-wakatime), for Chrome and Firefox. WakaTime lists its own options on [wakatime.com/figma](https://wakatime.com/figma).

## Point it at Parallax

The extension has its own settings; it does not read `~/.wakatime.cfg`.

- **API URL:** `https://your-parallax-server/api/hackatime/v1`, the address shown under [Settings → Editor key](/app/settings/#editor).
- **API key:** your editor key from the same place.

## See that it works

Open a design file and edit it. [Settings → Editor key](/app/settings/#editor) shows when the key was last used.

## What Parallax counts

Nothing is added to your total. The heartbeats are kept with your account.

---
title: "Xcode"
description: "Track Xcode with xcode-hackatime or WakaTime for Mac."
---

**We have not tried this ourselves.** This page comes from the plugin's own instructions and source, and from Parallax's code.

## Install

Use **one** of these.

- [xcode-hackatime](https://github.com/hackclub/xcode-hackatime), which [Hackatime's Xcode guide](https://hackatime.hackclub.com/docs/editors/xcode) uses. It installs from the Terminal; read that guide for the command and the permission macOS asks for.
- [WakaTime for Mac](https://github.com/wakatime/macos-wakatime): move the app to Applications and run it.

Both need the Accessibility permission to see what you edit.

## Point it at Parallax

Nothing to change in the plugin. It reads `~/.wakatime.cfg`, and the Parallax tracker already points that file at itself. [Check the setup](/docs/tools/#set-up-once) once.

## See that it works

1. Edit a file and save it.
2. Run `parallax wakatime`. It should say that editor plugins send to Parallax.
3. A few minutes later, open [Languages and tools](/app/?view=tools) and look for Xcode. It shows only once there is counted time for it.

## What Parallax counts

Parallax knows Xcode as an editor. Your keyboard and mouse input in it counts under the [counting rule](/docs/counting-rule/) when Parallax knows the project. The plugin helps with that, names the language, and vouches for your saves.

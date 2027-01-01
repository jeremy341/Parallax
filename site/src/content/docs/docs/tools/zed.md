---
title: "Zed"
description: "Track Zed with the Hackatime or WakaTime extension."
---

**We have not tried this ourselves.** This page comes from the plugin's own instructions and source, and from Parallax's code.

## Install

1. Open the extensions page with **Ctrl+Shift+X** (**Cmd+Shift+X** on macOS).
2. Search for [**hackatime**](https://hackatime.hackclub.com/docs/editors/zed) or [**wakatime**](https://github.com/wakatime/zed-wakatime) and install **one** of the two.
3. Trust your project if Zed asks. It does not run the extension in restricted mode.

## Point it at Parallax

Nothing to change in the plugin. It reads `~/.wakatime.cfg`, and the Parallax tracker already points that file at itself. [Check the setup](/docs/tools/#set-up-once) once.

## See that it works

1. Edit a file and save it.
2. Run `parallax wakatime`. It should say that editor plugins send to Parallax.
3. A few minutes later, open [Languages and tools](/app/?view=tools) and look for Zed. It shows only once there is counted time for it.

## What Parallax counts

Parallax knows Zed as an editor. Your keyboard and mouse input in it counts under the [counting rule](/docs/counting-rule/) when Parallax knows the project. The plugin helps with that, names the language, and vouches for your saves.

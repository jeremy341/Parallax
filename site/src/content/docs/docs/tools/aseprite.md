---
title: "Aseprite"
description: "Track Aseprite saves with wakatime-aseprite."
---

**We have not tried this ourselves.** This page comes from the plugin's own instructions and source, and from Parallax's code.

## Install

The extension is [wakatime-aseprite](https://github.com/espcaa/wakatime-aseprite), which [Hackatime's Aseprite guide](https://hackatime.hackclub.com/docs/editors/aseprite) uses.

1. Download it from its [releases page](https://github.com/espcaa/wakatime-aseprite/releases).
2. In Aseprite, open **Edit → Preferences → Extensions** and add the file.

It does not download `wakatime-cli` itself. If `parallax doctor` says it is not found, install another WakaTime plugin first, or run `parallax hackatime` if you also use Hackatime.

## Point it at Parallax

Nothing to change in the plugin. It reads `~/.wakatime.cfg`, and the Parallax tracker already points that file at itself. [Check the setup](/docs/tools/#set-up-once) once.

## See that it works

1. Draw something and save the file.
2. Run `parallax wakatime`. It should say that editor plugins send to Parallax.
3. A few minutes later, open [Languages and tools](/app/?view=tools) and look for Aseprite. It shows only once there is counted time for it.

## What Parallax counts

Parallax does not know Aseprite's window as an editor, so typing, clicking and drawing in it do **not** count. With the plugin, a save counts: the 30 seconds before and after it, while a computer of yours is not idle. The file must be [in a project](/docs/tools/#projects). Naming a project inside the plugin does not change this: Parallax goes by the file's folder.

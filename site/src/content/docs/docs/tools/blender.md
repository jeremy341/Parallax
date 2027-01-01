---
title: "Blender"
description: "Track Blender saves with Hackatime's Blender add-on."
---

**We have not tried this ourselves.** This page comes from the plugin's own instructions and source, and from Parallax's code.

## Install

The add-on is [Hackatime for Blender](https://github.com/hackclub/blender-hackatime), for Blender 4.2 or newer. WakaTime's own [blender-wakatime](https://github.com/wakatime/blender-wakatime) is the other choice; use only one.

1. Download [blender-hackatime.zip](https://github.com/hackclub/blender-hackatime/releases/latest/download/blender-hackatime.zip) and don't unzip it.
2. Drag the zip into the Blender window and press **OK**.
3. If Blender says the add-on can't send your time, press **Allow Online Access**. This is Blender's own setting and also lets other add-ons use the internet.

## Point it at Parallax

Nothing to change in the plugin. It reads `~/.wakatime.cfg`, and the Parallax tracker already points that file at itself. [Check the setup](/docs/tools/#set-up-once) once. Leave the API URL in the add-on's preferences as it is.

## See that it works

1. Save your `.blend` file, change something, and save again.
2. Run `parallax wakatime`. It should say that editor plugins send to Parallax.
3. A few minutes later, open [Languages and tools](/app/?view=tools) and look for Blender. It shows only once there is counted time for it.

## What Parallax counts

Parallax does not know Blender's window as an editor, so typing, clicking and drawing in it do **not** count. With the plugin, a save counts: the 30 seconds before and after it, while a computer of yours is not idle. The file must be [in a project](/docs/tools/#projects).

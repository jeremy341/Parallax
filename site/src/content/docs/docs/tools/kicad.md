---
title: "KiCad"
description: "Track KiCad saves with kicad-wakatime."
---

**We have not tried this ourselves.** This page comes from the plugin's own instructions and source, and from Parallax's code.

## Install

The tool is [kicad-wakatime](https://github.com/hackclub/kicad-wakatime), a small program that runs beside KiCad.

1. Download it from its [releases page](https://github.com/hackclub/kicad-wakatime/releases). Linux also needs `zenity`.
2. Open it and choose your `.kicad_pro` file.
3. Change KiCad's saving and backup settings as its [instructions](https://github.com/hackclub/kicad-wakatime#usage) say. It depends on them to notice your work.

## Point it at Parallax

Nothing to change in the plugin. It reads `~/.wakatime.cfg`, and the Parallax tracker already points that file at itself. [Check the setup](/docs/tools/#set-up-once) once. If its settings window shows an API URL and key already, leave them.

## See that it works

1. Keep the tool running and save your board.
2. Run `parallax wakatime`. It should say that editor plugins send to Parallax.
3. A few minutes later, open [Languages and tools](/app/?view=tools) and look for KiCad. It shows only once there is counted time for it.

## What Parallax counts

Parallax does not know KiCad's window as an editor, so typing, clicking and drawing in it do **not** count. With the plugin, a save counts: the 30 seconds before and after it, while a computer of yours is not idle. The file must be [in a project](/docs/tools/#projects).

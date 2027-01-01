---
title: "Unity"
description: "Track Unity scene saves with unity-hackatime."
---

**We have not tried this ourselves.** This page comes from the plugin's own instructions and source, and from Parallax's code.

## Install

The package is [unity-hackatime](https://github.com/Daniel-Geo/unity-hackatime), which [Hackatime's Unity guide](https://hackatime.hackclub.com/docs/editors/unity) uses.

1. In Unity, open **Window → Package Management → Package Manager**.
2. Press **+**, then **Install package from git URL**.
3. Paste `https://github.com/daniel-geo/unity-hackatime.git#package` and press **Install**.

## Point it at Parallax

The plugin keeps its own settings, under **Window → Hackatime**.

- **API URL:** `http://127.0.0.1:24826/wakatime/v1/`, with the slash at the end. This is the tracker on your computer.
- **API key:** the `api_key` in your `~/.wakatime.cfg`, which the tracker put there. If the file has an `[api_urls]` section, use the part after `|` on the line with port `24826`.

If Unity refuses a plain `http` address, allow it under **Project Settings → Player → Allow downloads over HTTP**.

## See that it works

1. Save a scene.
2. Run `parallax wakatime`. It should say that editor plugins send to Parallax.
3. A few minutes later, open [Languages and tools](/app/?view=tools) and look for Unity. It shows only once there is counted time for it.

## What Parallax counts

Parallax does not know the Unity editor's window as an editor, so typing, clicking and drawing in it do **not** count. With the plugin, a save counts: the 30 seconds before and after it, while a computer of yours is not idle. The file must be [in a project](/docs/tools/#projects). The C# you write in Rider or VS Code counts there as usual.

---
title: "Godot"
description: "Track Godot work with Godot Super Wakatime."
---

**We have not tried this ourselves.** This page comes from the plugin's own instructions and source, and from Parallax's code.

## Install

The plugin is [Godot Super Wakatime](https://github.com/BudzioT/Godot_Super-Wakatime), which [Hackatime's Godot guide](https://hackatime.hackclub.com/docs/editors/godot) uses.

1. Open your project in Godot.
2. Open the **AssetLib** tab and search for **Godot Super Wakatime**.
3. Press **Download**, then **Install**, and turn it on under **Project → Project Settings → Plugins**.

It is installed per project, so add it to each game.

## Point it at Parallax

Nothing to change in the plugin. It reads `~/.wakatime.cfg`, and the Parallax tracker already points that file at itself. [Check the setup](/docs/tools/#set-up-once) once.

## See that it works

1. Edit a script and save it.
2. Run `parallax wakatime`. It should say that editor plugins send to Parallax.
3. A few minutes later, open [Languages and tools](/app/?view=tools) and look for Godot. It shows only once there is counted time for it.

## What Parallax counts

Parallax knows Godot as an editor. Your keyboard and mouse input in it counts under the [counting rule](/docs/counting-rule/) when Parallax knows the project. The plugin helps with that, names the language, and vouches for your saves.

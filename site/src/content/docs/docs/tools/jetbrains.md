---
title: "JetBrains IDEs"
description: "Track IntelliJ IDEA, PyCharm, Rider and the others with the WakaTime plugin."
---

**We have not tried this ourselves.** This page comes from the plugin's own instructions and source, and from Parallax's code.

## Install

The plugin is [WakaTime](https://github.com/wakatime/jetbrains-wakatime), for IntelliJ IDEA, PyCharm, WebStorm, Rider, CLion and the rest. Parallax's installer adds it to the JetBrains IDEs it finds, so look first.

1. Open **Settings → Plugins**.
2. On **Marketplace**, search for **WakaTime**, press **Install**, and restart the IDE.

## Point it at Parallax

Nothing to change in the plugin. It reads `~/.wakatime.cfg`, and the Parallax tracker already points that file at itself. [Check the setup](/docs/tools/#set-up-once) once.

## See that it works

1. Edit a file and save it.
2. Run `parallax wakatime`. It should say that editor plugins send to Parallax.
3. A few minutes later, open [Languages and tools](/app/?view=tools) and look for your IDE. It shows only once there is counted time for it.

## What Parallax counts

Parallax knows the JetBrains IDEs as an editor. Your keyboard and mouse input in it counts under the [counting rule](/docs/counting-rule/) when Parallax knows the project. The plugin helps with that, names the language, and vouches for your saves.

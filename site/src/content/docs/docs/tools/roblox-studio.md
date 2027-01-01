---
title: "Roblox Studio"
description: "Roblox Studio time is not counted; code synced to files is."
---

**We have not tried this ourselves.** This page comes from the plugin's own instructions and source, and from Parallax's code.

**Parallax counts no time from inside Roblox Studio today.** It does not know Studio's window as an editor, and the scripts live in the place file, not in files of a project. If you write your code in files with [Rojo](https://rojo.space/) and an editor such as VS Code, that work counts like any other code.

## Install

The plugin with a setting for the server address is [Roblox Studio WakaTime](https://github.com/tacheometry/roblox-studio-wakatime), from the [Creator Hub](https://create.roblox.com/store/asset/76658431643665/WakaTime). [Hackatime's Roblox guide](https://hackatime.hackclub.com/docs/editors/roblox-studio) names a different plugin; we did not check whether that one can send elsewhere.

## Point it at Parallax

The plugin keeps its own settings.

- **API URL:** `https://your-parallax-server/api/hackatime/v1`, the address shown under [Settings → Editor key](/app/settings/#editor).
- **API key:** your editor key from the same place.

Studio may ask you to let the plugin make web requests to that address.

## See that it works

Edit a script. [Settings → Editor key](/app/settings/#editor) shows when the key was last used.

## What Parallax counts

Nothing is added to your total. The heartbeats are kept with your account.

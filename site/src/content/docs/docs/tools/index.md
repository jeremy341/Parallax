---
title: "Tools beyond code editors"
description: "Godot, Blender, Unity, KiCad and more: which plugin to use and what Parallax counts."
---

Parallax takes heartbeats from WakaTime and Hackatime plugins. **We have not tried any of the tools below ourselves.** Each page comes from the plugin's own instructions and from Parallax's code.

| Tool | Typing and clicking count | Saves count, with the plugin |
| --- | --- | --- |
| [Godot](/docs/tools/godot/) | Yes | Yes |
| [JetBrains IDEs](/docs/tools/jetbrains/) | Yes | Yes |
| [Neovim](/docs/tools/neovim/) | Yes | Yes |
| [Zed](/docs/tools/zed/) | Yes | Yes |
| [Xcode](/docs/tools/xcode/) | Yes | Yes |
| [Blender](/docs/tools/blender/) | No | Yes |
| [Unity](/docs/tools/unity/) | No, in the Unity editor | Yes |
| [KiCad](/docs/tools/kicad/) | No | Yes |
| [Aseprite](/docs/tools/aseprite/) | No | Yes |
| [Figma](/docs/tools/figma/) | No | No |
| [Roblox Studio](/docs/tools/roblox-studio/) | No | No |
| [Arduino IDE](/docs/tools/arduino/) | No | No plugin found |

## Set up once

You need the [Parallax tracker](/docs/install/). It sets up [editor heartbeats](/docs/wakatime/) when you install it: `~/.wakatime.cfg` points at the tracker, which passes heartbeats on to wherever they went before. Most plugins read that file.

```sh
parallax wakatime      # where plugins send now
parallax wakatime on   # send them to Parallax
```

If a Hackatime setup script rewrites the file later, the tracker points it back and passes heartbeats on with the new key.

Without the tracker, a plugin can send to your server with the [editor key](/app/settings/#editor). That adds **no time** to your total.

## Projects

Time with no project is not counted. Parallax takes the project from the folder of the file, not from a name set in the plugin. The easiest way to have one is a Git repository: run `git init` in the folder. Without Git, it must be under your home folder, in a code folder such as `~/Projects`, or have a file such as `project.godot` or `package.json`.

## Saves without a plugin

The tracker also notices saved files in a project it is already watching, which is one an editor, terminal or agent window has shown since it started. Such a save counts when you used the keyboard or mouse just before it. A plugin makes this dependable.

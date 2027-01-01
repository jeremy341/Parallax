---
title: "Neovim"
description: "Track Neovim with Hackatime's plugin or vim-wakatime."
---

**We have not tried this ourselves.** This page comes from the plugin's own instructions and source, and from Parallax's code.

## Install

Use **one** of these. With [lazy.nvim](https://lazy.folke.io):

```lua
-- Hackatime's plugin, for Neovim 0.10 or newer
{ "hackclub/neovim-hackatime", lazy = false }
-- or WakaTime's
{ "wakatime/vim-wakatime", lazy = false }
```

More ways to install are in [Hackatime's Neovim guide](https://hackatime.hackclub.com/docs/editors/neovim) and on [wakatime.com/neovim](https://wakatime.com/neovim).

## Point it at Parallax

Nothing to change in the plugin. It reads `~/.wakatime.cfg`, and the Parallax tracker already points that file at itself. [Check the setup](/docs/tools/#set-up-once) once.

## See that it works

1. Edit a file and save it.
2. Run `parallax wakatime`. It should say that editor plugins send to Parallax.
3. A few minutes later, open [Languages and tools](/app/?view=tools) and look for Neovim. It shows only once there is counted time for it.

## What Parallax counts

Parallax knows Neovim, in a terminal or a window such as Neovide, as an editor. Your keyboard and mouse input in it counts under the [counting rule](/docs/counting-rule/) when Parallax knows the project. The plugin helps with that, names the language, and vouches for your saves.

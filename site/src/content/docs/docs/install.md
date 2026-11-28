---
title: "Install and uninstall"
description: "What parallax install changes on your computer."
---

## Download installers

Check the [Parallax install page](https://parallax.dino.icu/install) first. If your system is not listed there, there is no verified download for it yet. Run the command below only once your system appears.

### Windows PowerShell

```powershell
irm https://parallax.dino.icu/install.ps1 | iex
```

### macOS

```sh
curl -fsSL https://parallax.dino.icu/install.sh | sh
```

### Linux

```sh
curl -fsSL https://parallax.dino.icu/install.sh | sh
```

On first install, sign in with Hack Club and approve your computer in the browser. Once the tracker syncs, your activity appears in the [dashboard](/app/). If you skipped sign-in, run `parallax login --server https://parallax.dino.icu` to connect later.

## What install does

1. Copies `parallax` and `parallaxd` into a folder for your user. Both files must be next to each other.
2. Starts `parallaxd` now, and sets it to start when you log in.
3. Adds the folder to your `PATH`. On Windows it also sets up your PowerShell profiles.
4. Points your WakaTime editor plugins at Parallax, and adds editor plugins that are missing.
5. If your plugins do not send to Hackatime yet, offers to set up Hackatime.
6. Tries to connect a Parallax account.

## Options

| Option | Effect |
| --- | --- |
| `--no-login` | Skips step 6 |
| `--keep-wakatime` | Does not point your WakaTime plugins at Parallax |
| `--server URL` | Uses another server |

If you build from source and want to keep this run local, use `--no-login`. Add `--keep-wakatime` to leave your editor setup alone:

```sh
./target/release/parallax install --no-login --keep-wakatime
```

:::note
These two options do not skip step 5. If Hackatime is not set up on your computer, the installer can still open a browser or ask for your Hackatime key.
:::

## Install folder

| System | Folder |
| --- | --- |
| Windows | `%LOCALAPPDATA%\Programs\Parallax` |
| macOS | `~/Library/Application Support/Parallax/bin` |
| Linux | `~/.local/bin` |

## Uninstall

```sh
parallax uninstall
```

This stops Parallax, removes it from startup and from your `PATH`, removes the editor plugins that Parallax added, puts your earlier WakaTime setting back if it still points at Parallax, and deletes the programs.

**Your tracked data is kept.** Delete the [data folder](/docs/first-look/#where-the-log-lives) yourself if you want it gone.

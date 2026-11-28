---
title: "Install and uninstall"
description: "One-line setup, Hack Club sign-in, and what installing changes on your computer."
---

## Download installers

The one-line setup scripts are hosted. Each script still needs a published, signed release for your computer before it can install the tracker. Check the [hosted install page](https://parallax.dino.icu/install) for the current release and available systems. If it says **Downloads unavailable**, or your system is not listed, [build from source](/docs/build-from-source/) instead.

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

## Connect your computer

1. Install and run the tracker on the computer you want to track.
2. Sign in with Hack Club and approve that computer when the browser opens. If you skipped sign-in or built from source, run:

   ```sh
   parallax login --server https://parallax.dino.icu
   ```

3. Open the [dashboard](/app/) with the same Hack Club account. Once the tracker has synced, the dashboard shows your counted time and agent runtime separately. Check **Computers** if you want to see which devices are linked.

Dashboard sign-in alone does not install the tracker or import Hackatime hours. To track without linking an account, use [local mode](/docs/first-look/#start-local-tracking).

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

If you build from source and want to install without prompting for sign-in or repointing WakaTime, use:

```sh
./target/release/parallax install --no-login --keep-wakatime
```

:::note
These options do not disconnect a previously linked account or skip step 5. If Hackatime is not set up, the installer can still open a browser or ask for a Hackatime key. Use [local mode](/docs/first-look/#start-local-tracking) if you want to skip account sync and integration setup for this run.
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

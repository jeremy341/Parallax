---
title: "Install and uninstall"
description: "One-line setup, Hack Club sign-in, and what installing changes on your computer."
---

## Systems

- **Windows:** Windows 10 or later, 64-bit. On ARM computers it needs Windows 11.
- **macOS:** macOS 12 (Monterey) or later, Intel or Apple silicon.
- **Linux:** x86_64 or ARM64.

## Download installers

The one-line setup scripts are hosted. Each script still needs a published, signed release for your computer before it can install the tracker. The download status above shows which systems have a signed release. If yours is unavailable, [build from source](/docs/build-from-source/) instead.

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
4. Connects WakaTime editor heartbeats and adds the editor plugin where it is missing.
5. Tries to connect a Parallax account.

You can leave an existing local tracker running. Starting in Parallax 0.1.19, if WakaTime already sends to a local tracker on port `24816`, the installer adds Parallax on port `24826` without changing the primary URL or key. See [WakaTime and Hackatime](/docs/wakatime/) for what is forwarded and how to check the routes.

## Options

| Option | Effect |
| --- | --- |
| `--no-login` | Installs without prompting to connect an account |
| `--keep-wakatime` | Skips setting up the editor heartbeat integration |
| `--server URL` | Uses another server |

If you build from source and want to install without prompting for sign-in, use:

```sh
./target/release/parallax install --no-login
```

:::note
An already linked tracker keeps its account. Use [local mode](/docs/first-look/#start-local-tracking) to run without syncing.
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

This stops Parallax, removes it from startup and from your `PATH`, removes the editor plugins that Parallax added, and deletes the programs. For WakaTime, it removes Parallax’s extra route if it still owns that entry, or restores the earlier destination if Parallax was still the primary route. It does not remove an existing tracker’s primary route.

**Your tracked data is kept.** Delete the [data folder](/docs/first-look/#where-the-log-lives) yourself if you want it gone.

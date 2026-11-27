---
title: "Install and uninstall"
description: "What parallax install changes on your computer."
---

:::caution[Read this first]
`parallax install` changes startup, PATH and editor integration. Check the release's platform smoke results before using it. You do not need installation to try [`report` and `verify`](/docs/first-look/).
:::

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

For local-only use, choose `--no-login`. Add `--keep-wakatime` if you do not want your editor setup changed:

```sh
./target/release/parallax install --no-login --keep-wakatime
```

:::note
These two options do not skip step 5. If Hackatime is not set up on your computer, the installer can still open a browser or ask for your Hackatime key.
:::

For a tested central service, use `--server URL` with the actual operator-provided origin. The default `parallax.example` is a placeholder. Do not execute a placeholder download command or assume a CI artifact is production signed.

## Upgrade from raw-path logs

New capture uses keyed opaque file and project IDs before sealing. Friendly names stay in a private local map visible with `parallax projects`. Older logs are not rewritten. To keep old local history without uploading it to a new metadata-only service, run:

```sh
parallax login --from-now --server https://YOUR-VERIFIED-SERVICE
```

This revokes the previous device and starts a fresh upload boundary. A failed revocation leaves the prior account/cursor unchanged. It does not erase data already uploaded; use the account's retention or deletion controls separately.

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

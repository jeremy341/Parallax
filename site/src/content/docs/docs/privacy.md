---
title: "Privacy"
description: "What goes into the log, what never does, and where it goes."
---

## In the log

- Times of events.
- The class of the front window and a recognized agent app when available.
- Project names.
- Paths of saved, edited and committed files, relative to the project.
- Line counts, commit ids and git's commit dates.
- Word counts for prompts, answers and replies, plus counts describing how a prompt was laid out.
- Model and agent names where the agent's log has them, and session ids.
- Which seconds had input.

:::note
Project names and file paths can reveal what you are working on. Treat the log as private.
:::

## Not in the log

- Your code.
- The text of your prompts or of the agent's replies.
- Window titles and web addresses.
- Screenshots or recordings.

The tracker reads agents' own log files to get its counts. It does not copy the text into its log.

## Keeping a folder out

[`parallax exclude`](/docs/exclude-and-pause/) leaves a folder out from then on. What was recorded before stays.

## Where it goes

Local mode keeps the log on your disk. Parallax has no hosted server configured by default.

- **Upload:** the upload code is still in the tracker. Its default server address is the placeholder `parallax.example`.
- **WakaTime heartbeats:** if your editor plugins are pointed at Parallax, each heartbeat is passed on to where it went before, such as Hackatime. See [WakaTime and Hackatime](/docs/wakatime/).
- **Token stats:** if you connect an account, you can opt in to token totals in account settings. Supported readers report token counts and model names without prompt text. Sharing those totals on your public profile is a separate choice. Local mode skips token collection and upload.

## On a shared computer

On macOS and Linux, the data folder is set so that only your account can open it. On Windows it sits inside your local application data folder.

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
- Which seconds had input (keyboard and mouse together, not actual keys).
- For supported T3 Code installs, a completed reply marker with a project and time, not message text, titles, IDs, or file content. The reader opens the local database read-only. Reading estimates can use already-recorded relative file paths; no new tab history is collected.
- With the optional extension documentation context enabled, only a coarse `docs` class. The URL, title and page text stay in the browser.

:::note
Project names and file paths can reveal what you are working on. Treat the log as private.
:::

## Not in the log

- Your code.
- The text of your prompts or of the agent's replies.
- Window titles and web addresses.
- Screenshots or recordings.

The tracker reads agents' own log files to get its counts. It does not copy the text into its log.

## Optional documentation context

This switch is **off by default**. To opt in, open the Parallax browser extension popup and check **Include documentation-tab context**. Uncheck it to stop future documentation classification. The choice is local to that browser profile; [dashboard Settings → Time tracking](/app/settings/#tracking) explains where to find it but cannot switch it on remotely.

On supported documentation sites, the extension labels the active tab as `docs`. It does not send the URL, hostname, title, or page contents. A docs label does not award time by itself: V10 still needs observed input and project association. Localhost testing is separate. This option is not screen recording or general browsing telemetry.

## Active Markdown editor evidence

This is off by default. For a tracker build that includes the pane endpoint, install the [Parallax Active Editor VS Code extension](https://github.com/jeremy341/Parallax/tree/feat/observed-time-evidence-v10/tracker/vscode-extension) from source and enable **Parallax Active Editor: Enabled**. This is not a Marketplace release.

The extension reports only keyboard- or mouse-caused selection changes in the active local Markdown text editor, plus an anonymous clear on a pane switch or window blur. The request goes to the local tracker. It never includes selections, file text, mouse coordinates, keystrokes, other filenames, or a browser URL. The tracker applies exclusions and keeps only the project-relative Markdown path and the event time, which can sync as ordinary tracking metadata if the device is linked. Pinned tabs, other panes, rendered previews, remote files, and editor windows without this integration do not provide Markdown reading evidence. VS Code does not expose reliable focus for every sidebar widget; these signals support a capped estimate and do not prove attention.

## Keeping a folder out

[`parallax exclude`](/docs/exclude-and-pause/) leaves a folder out from then on. What was recorded before stays.

## Where it goes

- **Local mode:** [tracking in local mode](/docs/first-look/#start-local-tracking) keeps your log on your computer and skips account sync.
- **Linked computers:** if you connect your tracker to an account, it sends batches of recorded events to the Parallax server you linked, normally `https://parallax.dino.icu`. The [dashboard](/app/) uses this data to show your activity. Keep in mind that project names, relative file paths, and activity times can be sensitive even without code or prompt text.
- **Visibility:** sharing a profile is separate from signing in or linking a computer. The [leaderboard](/leaderboards) includes only public profiles. Use [Settings](/settings) to control profile visibility and manage linked computers.
- **WakaTime heartbeats:** if your editor plugins are pointed at Parallax, each heartbeat is passed on to where it went before, such as Hackatime. See [WakaTime and Hackatime](/docs/wakatime/).
- **Token stats:** if you connect an account, you can opt in to token totals in [Settings](/settings). Supported readers report token counts and model names without prompt text. Sharing those totals on your public profile is a separate choice. Local mode skips token collection and upload.

## On a shared computer

On macOS and Linux, the data folder is set so that only your account can open it. On Windows it sits inside your local application data folder.

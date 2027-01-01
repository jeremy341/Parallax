---
title: "WakaTime and Hackatime"
description: "How editor heartbeats pass through Parallax."
---

Parallax 0.1.19 sets up editor heartbeats by default. A heartbeat is an activity signal from a WakaTime-compatible editor plugin. It is separate from account sync and does not come from your open browser tab.

## What happens

**If WakaTime already sends to a local tracker on port `24816`**, Parallax leaves the primary URL and key alone and adds a separate route in WakaTime’s `[api_urls]` section:

| Tracker | Local endpoint |
| --- | --- |
| Existing local tracker (primary) | `http://127.0.0.1:24816/wakatime/v1` |
| Parallax (extra) | `http://127.0.0.1:24826/wakatime/v1` |

A WakaTime client that supports additional API URLs sends a copy to each tracker. The existing tracker keeps forwarding its copy as configured. Parallax uses its copy for tracking and does not relay that copy onward, so this setup does not add a second Parallax relay to Hackatime. Other editor routes can still affect what reaches Hackatime. The fan-out was checked with WakaTime CLI 2.28.4; a client that does not support `[api_urls]` may only send to the primary route. Parallax does not overwrite a conflicting entry it does not own.

**Without an existing primary local tracker on port `24816`**, Parallax can set itself as the primary route, record the heartbeats, and forward them to the previous destination. Parallax’s local route cannot receive heartbeats while its listener on port `24826` is unavailable.

For Godot, Blender, Unity, KiCad and other programs, see [Tools beyond code editors](/docs/tools/).

## Control it

```sh
parallax wakatime
parallax wakatime on
parallax wakatime off
```

With no argument, it shows whether the current WakaTime configuration routes to Parallax. `on` sets up the integration; `off` removes the Parallax route if it still owns it, restoring the previous destination only if Parallax was the primary route. [`parallax uninstall`](/docs/install/#uninstall) uses the same cleanup. To skip setting up this integration during installation, pass `--keep-wakatime`.

## The extra copy

The tracker can also run its own copy of `wakatime-cli` with AI sync turned on, to see what Hackatime would get from agents' logs. Those results stay in Parallax as `ai_heartbeat` events and are never counted.

## Hackatime

```sh
parallax hackatime
```

This sets up your WakaTime plugins to send to Hackatime. If the existing local tracker owns the primary route, configure Hackatime there or in your editor instead; Parallax will not replace that route. Parallax is not an official Hack Club product.

## Your Hackatime account

Settings → Hackatime in the dashboard connects the server to your own Hackatime account. It is separate from the local setup above and does nothing until you save your Hackatime API key or pick an export file.

**Import.** With a key, Parallax asks Hackatime for your time per day and project for the last 365 days. Without one, pick the `.json` file from a Hackatime export (unzip the download first); your browser passes on only its times and project names. Importing again replaces those days. Imported time is shown to you as “from Hackatime” and is never counted, submitted or public.

**Send.** Off until you turn it on, and only time from then on. Parallax sends your counted time as heartbeats with the editor `parallax`, carrying the project's name, the times, and a language where an editor plugin reported one. No prompts, notes, file names or file contents. Agent runtime and hidden projects are left out.

- If another Hackatime plugin also reports from your editor, the same work is counted twice there. So it is if the Parallax tracker on your computer already passes editor heartbeats on to Hackatime, as it does when it took over as the primary route (see above).
- Time is sent about 15 minutes after it happens. A stretch already accepted is not sent again. Time that arrives more than seven days late is not sent.
- Hackatime adds up the gaps between heartbeats, two minutes at most each. After a break, a stretch under two minutes is left out, and the first stretch Hackatime ever gets, or the first of a day, can show up to two minutes short there.
- If Hackatime can't be reached, Parallax tries again later. If it refuses the key, sending stops and the dashboard says so.

The server keeps the key so it can use it; it is not encrypted in the database, and the dashboard never shows it again. “Forget key and imports” deletes it.

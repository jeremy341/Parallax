---
title: "WakaTime and Hackatime"
description: "How editor heartbeats pass through Parallax."
---

Editor heartbeats are enabled when you install Parallax. Many editors already send these heartbeats using a WakaTime-compatible plugin.

## What happens

If Kairos is already configured, Parallax adds a second destination in WakaTime. Your editor sends each tracker its own copy, and Kairos continues forwarding its copy as before.

Otherwise, your editor sends heartbeats to Parallax, which records what it needs and passes them on to the previous destination. If another program is using Parallax's port (24826), Parallax pauses its local editor integration until the port is free.

## Control it

```sh
parallax wakatime
parallax wakatime on
parallax wakatime off
```

With no argument, it shows where your plugins point now. `off` removes the route to Parallax and restores the previous destination if Parallax was the primary route. [`parallax uninstall`](/docs/install/#uninstall) does the same.

## The extra copy

The tracker can also run its own copy of `wakatime-cli` with AI sync turned on, to see what Hackatime would get from agents' logs. Those results stay in Parallax as `ai_heartbeat` events and are never counted.

## Hackatime

```sh
parallax hackatime
```

This sets up your WakaTime plugins to send to Hackatime, by signing in or by pasting your API key. Parallax is not part of Hackatime or Hack Club.

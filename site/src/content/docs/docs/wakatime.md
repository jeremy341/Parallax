---
title: "WakaTime and Hackatime"
description: "How editor heartbeats pass through Parallax."
---

Many editors already send "heartbeats" with a WakaTime plugin, to WakaTime or to Hackatime. Parallax can sit in between.

## What happens

1. Parallax points your WakaTime configuration at itself, on your own computer.
2. Your editor plugins send heartbeats to Parallax.
3. Parallax notes what it needs in the log and **passes each heartbeat on to where it went before**.

If another program changes the configuration back, the tracker points it at Parallax again. If another program is using Parallax's port (24816), Parallax gives the plugins their earlier settings back until the port is free.

## Control it

```sh
parallax wakatime
parallax wakatime on
parallax wakatime off
```

With no argument, it shows where your plugins point now. `off` puts your earlier setting back. [`parallax uninstall`](/docs/install/#uninstall) does the same.

## The extra copy

The tracker can also run your own `wakatime-cli` with AI sync turned on, to see what Hackatime would get from agents' logs. Those results are logged as `ai_heartbeat` events, are never counted, and that run sends nothing.

## Hackatime

```sh
parallax hackatime
```

This sets up your WakaTime plugins to send to Hackatime, by signing in or by pasting your API key. Parallax is not part of Hackatime or Hack Club.

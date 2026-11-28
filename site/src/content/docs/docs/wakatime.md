---
title: "WakaTime and Hackatime"
description: "How editor heartbeats pass through Parallax."
---

Many editors already send "heartbeats" with a WakaTime plugin, to WakaTime or to Hackatime. Parallax can sit in between if you opt in. Its default installation leaves your editor settings alone and works alongside Kairos.

## What happens

1. `parallax wakatime on` points your WakaTime configuration at Parallax on your computer.
2. Your editor plugins send heartbeats to Parallax.
3. Parallax notes what it needs in the log and **passes each heartbeat on to where it went before**.

If Kairos already receives your editor heartbeats, Parallax leaves their routing with Kairos. If another program is using Parallax's port (24826), Parallax gives the plugins their earlier settings back until the port is free.

## Control it

```sh
parallax wakatime
parallax wakatime on
parallax wakatime off
```

With no argument, it shows where your plugins point now. `off` puts your earlier setting back. [`parallax uninstall`](/docs/install/#uninstall) does the same.

## The extra copy

The tracker can also run its own copy of `wakatime-cli` with AI sync turned on, to see what Hackatime would get from agents' logs. Those results stay in Parallax as `ai_heartbeat` events and are never counted.

## Hackatime

```sh
parallax hackatime
```

This sets up your WakaTime plugins to send to Hackatime, by signing in or by pasting your API key. Parallax is not part of Hackatime or Hack Club.

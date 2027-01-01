---
title: "Exclude and pause"
description: "Keep folders out of the log, or stop for a while."
---

## Exclude a folder

Run this inside the folder, or give a path:

```sh
parallax exclude
parallax exclude ./client-work
```

From then on, Parallax records nothing from that folder: no prompts, edits, commits, file names or time spent there. **What it recorded before stays in the log.** When Parallax passes your editor heartbeats on to WakaTime or Hackatime, it leaves out the ones from that folder.

```sh
parallax exclude --list
parallax exclude --remove ./client-work
```

Time spent in a folder while it was excluded stays unrecorded after you remove it from the list.

## Turn tracking off or on

In desktop Parallax 0.1.20 or later, choose **Turn tracking off** from the Parallax tray menu, where available. Choose **Turn tracking on** to start collecting again. You can also run:

```sh
parallax tracking off
parallax tracking on
```

Off applies to this computer and stays off after a restart. Parallax does not collect new activity or fill in time from that interval after you turn it back on. Previous activity is kept and may still sync. Your other tracker and existing editor heartbeat forwarding continue as before. Use a timed pause if you want tracking to resume automatically.

## Pause

```sh
parallax pause
parallax pause 1h
parallax pause tomorrow
parallax resume
```

With no value, the pause lasts 30 minutes. You can give minutes or hours, such as `45m` or `3h`, or `tomorrow`. A new pause replaces the one before it, so you can shorten a pause and the time after its new end counts again. A pause lasts at most 25 hours in the counting rule; tracking off lasts until you turn it on. These commands talk to the background program, so `parallaxd` must be running. Turning tracking off stops only that computer.

### Pauses and several computers

A timed pause stops counting on all your computers. `parallax resume` on any of them ends it for counting, once that computer has sent it to the server. The computer where you set the pause still records nothing until its own pause ends or you resume there, and the other computers' `parallax status` does not show the pause. Turning tracking on does not end a pause set on another computer.

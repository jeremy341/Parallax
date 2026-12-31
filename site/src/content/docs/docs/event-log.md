---
title: "The event log"
description: "One JSON line per event, chained by hashes."
---

The log is a plain text file for each day, `events-YYYY-MM-DD.jsonl`, with one JSON object per line. You can open it and read it.

## A line

This is a real line, spread out, with the hashes shortened:

```json
{
  "v": 1,
  "ts": 1795646269.531,
  "kind": "present",
  "input": "0000000000ff8f3",
  "prev": "6933350c…2e2afa",
  "hash": "19d58103…a174d2"
}
```

| Field | Meaning |
| --- | --- |
| `v` | Format version |
| `ts` | Time, in Unix seconds |
| `kind` | What happened |
| `project`, `harness` | The project and the agent or tool, where known |
| `prev`, `hash` | The hash chain |

## The input record

`input` is 15 hexadecimal digits. Each of 60 bits stands for one second of the minute before `ts`, and is set if that second had input. It says nothing about which keys or where the mouse went.

## Kinds of event

| Kind | Records |
| --- | --- |
| `start`, `backends`, `wakatime_setup` | How the tracker is running |
| `focus` | The class of the front window, for example `editor` or `agent_terminal` |
| `present`, `idle` | Input, and going idle |
| `prompt` | Word count, whether it looked pasted, counts describing its layout, the session, and the model where known |
| `agent_start`, `reply_done` | A turn starting and finishing, with reply word, tool and changed-file counts |
| `background_start`, `background_done` | A turn no person's prompt began starting and finishing: the session and the project, nothing else. Never credited |
| `reading_offer` | A completed reply became available in a supported local agent app; no reply text or identifier |
| `editor_document` | An optional project-scoped fingerprint of the active Markdown document |
| `screen_text` | Which parts of a file or docs page are in front, at each change: whether it is an editor or a docs page, and per part a salted hash and a word count. No text, path, title or address |
| `back` | Input returned after going idle, and when the last input before it was. Written only when the screen was seen to be unlocked and the computer awake all through |
| `window_kind` | Only if you [turned it on](/docs/privacy/#what-windows-are-for): what the window in front is for, one word from a fixed list, or nothing when that stops being known. Never counted |
| `answered` | When and how a person answered an agent question, plan, or permission request, with word counts |
| `file_save`, `diff`, `commit` | Saved and changed files, line counts, commit ids and git's dates |
| `agent_edit`, `agent_commit` | What the agent edited and committed |
| `heartbeat`, `ai_heartbeat` | Editor and agent heartbeats in WakaTime's format |
| `project_alias` | A project was renamed or gained a remote |
| `pause`, `resume` | Pausing and resuming |
| `environment` | Whether the computer is a virtual machine and whether the session is remote, at start and on change. Never counted |
| `receipt` | The server's signed receipt for an earlier upload, so that later lines show they were written after it. Never counted |

## The hash chain

Each line's `hash` is a BLAKE3 hash of the previous line's hash and this line's content. `parallax verify` recomputes the chain.

- It **shows** a line that was edited without recomputing the hashes, or one removed from the middle.
- It **does not stop** someone from rewriting the whole file and computing new hashes. On its own, it is not proof that a log is genuine.

Without `--date`, `verify` checks every day's file from the very first event. It exits with code 1 if the chain is broken.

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
| `project`, `harness` | Opaque project identity and bounded tool identifier, where known |
| `prev`, `hash` | The hash chain |

Newly captured file/project names become keyed `file:v1:` / `project:v1:` tokens before sealing. Friendly project names remain in a private local map, displayed by `parallax projects`; that command uploads nothing. Older logs are not rewritten, so they can still contain raw names and paths. See [Privacy](/docs/privacy/) for the fresh-upload migration and explicit website labeling controls.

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
| `answered` | You answered the agent, with word counts |
| `file_save`, `diff`, `commit` | Saved and changed files, line counts, commit ids and git's dates |
| `agent_edit`, `agent_commit` | What the agent edited and committed |
| `heartbeat`, `ai_heartbeat` | Allowlisted editor/agent timing metadata with opaque file/project identities |
| `project_alias` | A project was renamed or gained a remote |
| `pause`, `resume` | Pausing and resuming |

## The hash chain

Each line's `hash` is a BLAKE3 hash of the previous line's hash and this line's content. `parallax verify` recomputes the chain.

- It **shows** a line that was edited without recomputing the hashes, or one removed from the middle.
- It **does not stop** someone from rewriting the whole file and computing new hashes. On its own, it is not proof that a log is genuine.

Without `--date`, `verify` checks every day's file from the very first event. It exits with code 1 if the chain is broken.

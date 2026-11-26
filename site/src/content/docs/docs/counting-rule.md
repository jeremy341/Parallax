---
title: "The counting rule"
description: "credit_v8: what is counted, its constants, and which of them are guesses."
---

The current rule is `credit_v8`, in `crates/core/src/credit.rs`. Older rules are kept so that you can count the same day again and compare:

```sh
parallax report --date 2026-11-25 --rule v7
```

The rules you can pick are `v1`, `v3`, `v4`, `v5`, `v6`, `v7` and `v8`.

## What the report calls each kind of time

| Name in the report | Roughly |
| --- | --- |
| typing | Time estimated for writing prompts and typed answers |
| reading/thinking | Time estimated for reading what the agent showed you |
| editing | Time with evidence that you edited files yourself |
| terminal, testing, docs, web agent | Time in those kinds of window |
| bridging time | Short gaps joined between two moments in one project |
| trips | Short visits to another window inside a joined gap |

## Typing and reading are estimates

The rule does not time you while you type or read. It works out a budget from word counts.

- **Typing:** the words in a prompt divided by an assumed 35 words a minute. Prompts under 3 words get none.
- **Reading:** the words the agent showed divided by an assumed 230 words a minute.

:::caution
Both speeds are assumptions. They have not been measured, and people differ widely.
:::

## Constants

| Constant | Value | Used for |
| --- | --- | --- |
| `TYPE_WPM` | 35 | Typing budget |
| `READ_WPM` | 230 | Reading budget |
| `MIN_PROMPT_WORDS` | 3 | Shortest prompt that earns typing time |
| `PASTE_TYPED_WORDS_CAP` | 60 words | Most typed words credited for a pasted prompt |
| `THINK_SECS` | 120 s | Thinking allowance |
| `ANSWER_THINK_SECS` | 30 s | Extra time for answering a question from the agent |
| `ANSWER_MAX_SECS` | 600 s | Most time for one answer |
| `PRESENT_SECS` | 60 s | Length of one input record |
| `BRIDGE_MAX_SECS` | 180 s | Longest gap that can be joined |
| `TRIP_MAX_SECS` | 30 s | Longest trip away inside a joined gap |
| `BRIDGE_ANCHOR_SECS` | 5 s | Activity needed on each side of a joined gap |
| `BRIDGE_WAIT_SECS` | 30 s | While an agent runs, how far past your last input a gap counts |
| `TURN_MAX_SECS` | 4 h | Latest end for an agent turn with no reply |
| `PAUSE_MAX_SECS` | 25 h | Longest pause |

## Bridging

A gap of at most 3 minutes between two moments credited to the same project can be joined. The rule asks for at least 5 seconds of activity in that project's windows both before and after. While an agent turn is running in the project, the gap only counts up to 30 seconds after your last input.

## Try other values

With `--json --spans`, you can override constants to see how the result changes:

```sh
parallax report --date 2026-11-25 --json --spans --tune KEY=VALUE
```

---
title: "Supported agents"
description: "The agent logs that the tracker has a reader for."
---

The tracker reads each agent's own log files. These have a reader in `tracker/crates/core/src/sources/`:

| Agent or extension | Agent edits traced |
| --- | --- |
| Claude Code | Yes |
| Codex | Yes |
| opencode | Yes |
| Gemini CLI | Yes |
| Qwen Code | Yes |
| GitHub Copilot CLI | Yes |
| Antigravity | Yes |
| GitHub Copilot | No |
| Cursor | Yes |
| Cline | No |
| Roo Code | No |
| Kilo extension | No |
| Kilo CLI | Yes |
| Pi | Yes |
| Oh My Pi (`omp`) | Partial: compatible top-level tool results |
| Hermes Agent | Yes |
| Amp | Yes |
| Junie | Yes |
| Warp | No |
| Command Code | No |
| Freebuff | Yes |
| Qoder CLI | Yes |
| Zed agent | Yes |
| Kimi Code | Yes |
| fx | Yes |
| Grok Build | Yes |

The "Yes" and "No" answers come from the code: a reader that turns the agent's file changes into edit events is "Yes". They have not been checked against a live log from every agent. Junie's reader was checked against a sample log, which records the path of each changed file. Warp's table keeps only the prompts, and its conversation record counts changed files without naming them. The Command Code reader reads prompts only, because the sample it was built from has no assistant or tool records to check.

[Oh My Pi](https://github.com/can1357/oh-my-pi/blob/main/docs/session.md) has its own harness identity. The reader uses local JSONL under `~/.omp/agent/sessions` or the Linux XDG sessions directory. To point Parallax at a custom store, set `PARALLAX_OMP_SESSION_DIR` to the sessions directory in the tracker’s environment. It projects prompts, replies, and recognized tool results into the same metadata as Pi. It does not read nested subagent journals, archived sessions, or remote stores.

The tracker recognizes T3 Code’s desktop window and uses its local V2 database to resolve matching projects and tell which prompts a person typed there, on the web, desktop or phone, for Claude Code, Codex, OpenCode, Copilot CLI and Pi. Prompts an agent or a scheduled task sent through it are left out. It can also emit a content-free marker when a completed assistant reply is available in a local T3 project. This complements provider logs rather than duplicating agent runtime. Missing, remote-only, or unsupported databases do not provide these signals.

The Freebuff reader was run on two real chats, which gave two prompts and two replies. Those chats had no tool calls, so its edit and commit reading is untested with a real session.

The Qoder CLI reader was run on 56 real transcripts and gave plausible counts. A `-p` run is marked like a typed prompt, so it is only left out when Qoder's own debug log says the run was not interactive; that check is untested with a real `-p` run.

The Zed reader is untested with a real session: the one `threads.db` it was checked against held no threads. Zed stores no time on a message, so a prompt is timed when the tracker first sees it, and what was written while the tracker was not running is left out. Zed stays an editor window.

The Kimi Code reader is untested with a real session. A `-p` run is told apart by its permission mode and the terminal's input history, so in `auto` mode a prompt typed in the web UI is left out too.

The fx reader is untested with a real session.

The Grok Build reader is untested with a real session.

## Token counts from other tools

With token stats on, the tracker reads token counts from Claude Code, Codex, OpenCode, Antigravity and Grok Build. The Grok Build counts are untested with a real session. For any other tool, its plug-in or your own script can write them into a folder on your computer: [how to write one](https://github.com/jeremy341/Parallax/blob/main/tracker/docs/token-plugins.md). Those counts are marked self-reported and are never counted as time.

"Agent edits traced" means the agent's log says which files it changed, so the tracker can separate the agent's edits from yours.

:::caution
A reader in the code does not mean the agent has been tried with this build. Agents change their log formats, and a reader can fall behind.
:::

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
| Kilo (extension and CLI) | No |
| Pi | Yes |
| Hermes Agent | Yes |
| Amp | Yes |
| Junie | Yes |
| Warp | No |
| Command Code | No |

The "Yes" and "No" answers come from the code: a reader that turns the agent's file changes into edit events is "Yes". They have not been checked against a live log from every agent. Junie's reader was checked against a sample log, which records the path of each changed file. Warp's table keeps only the prompts, and its conversation record counts changed files without naming them. The Command Code reader reads prompts only, because the sample it was built from has no assistant or tool records to check.

There is also a file for T3 Code that helps tell which messages came from a person.

"Agent edits traced" means the agent's log says which files it changed, so the tracker can separate the agent's edits from yours.

:::caution
A reader in the code does not mean the agent has been tried with this build. Agents change their log formats, and a reader can fall behind.
:::

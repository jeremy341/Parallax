---
title: "Supported agents"
description: "The agent logs that the tracker has a reader for."
---

The tracker reads each agent's own log files. These have a reader in `crates/core/src/sources/`:

| Agent or extension | Agent edits traced |
| --- | --- |
| Claude Code | Yes |
| Codex | Yes |
| opencode | Yes |
| Gemini CLI | Yes |
| Qwen Code | Yes |
| GitHub Copilot CLI | Yes |
| Antigravity | Yes |
| GitHub Copilot | |
| Cursor | |
| Cline | |
| Roo Code | |
| Kilo (extension and CLI) | |
| Pi | |
| Hermes Agent | |
| Amp | |

There is also a file for T3 Code that helps tell which messages came from a person.

"Agent edits traced" means the rule's list of tools whose logs say which files the agent changed. That helps separate the agent's edits from yours.

:::caution
A reader in the code does not mean the agent has been tried with this build. Agents change their log formats, and a reader can fall behind.
:::

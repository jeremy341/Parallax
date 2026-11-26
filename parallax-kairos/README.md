# Parallax

Parallax tracks your focus time while you build with AI: writing prompts, reading what the agent did, fixing code and testing your app.

## Install

Windows (PowerShell):

```
irm https://parallax.example/install.ps1 | iex
```

macOS and Linux:

```
curl -fsSL https://parallax.example/install.sh | sh
```

It installs for your user only, starts when you log in, and opens your browser to connect your account. Open a new terminal afterwards to use the `parallax` command.

## Works with

Claude Code, Codex, Cursor, GitHub Copilot, Antigravity, Gemini CLI, Cline, Roo Code, Kilo, opencode, Qwen Code, Pi and Hermes Agent, plus any editor or terminal. An optional browser extension counts the time you spend testing your app on localhost.

After install, WakaTime editor plugins send their heartbeats to Parallax, and Parallax passes every heartbeat on to where they went before (Hackatime for most people). Editors that have no WakaTime or Hackatime plugin yet get Hackatime's, and `parallax uninstall` takes out only the plugins Parallax added.

## Privacy

Parallax sends times, counts, project names and which files in a project you worked on. Your code, prompts, the agent's replies, window titles and tab addresses stay on your computer, and Parallax doesn't take screenshots.

- `parallax exclude <folder>` keeps a folder out completely.
- `parallax pause [30m|1h|2h|tomorrow]` pauses tracking, `parallax resume` starts it again.
- `parallax uninstall` removes Parallax and keeps what it saved on your computer.

## For programs

The read API follows Hackatime's public API, so if your program reads from Hackatime, you can switch to Parallax by changing the base URL.

## License

AGPL-3.0

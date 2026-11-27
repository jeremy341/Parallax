# Parallax

Parallax tracks your focus time while you build with AI: writing prompts, reading what the agent did, fixing code and testing your app.

## Build and connect

Use the [root README](../README.md) and [development guide](../docs/development.md) for the active workspace, PostgreSQL service and dashboard. Build the desktop programs with:

```sh
cargo build --locked --release -p parallax-cli -p parallax-agent
```

There is no verified public production origin or signed binary release recorded here. `parallax.example` in old defaults is a placeholder. Use `parallax login --server URL` with your tested service; inspect installation effects before `parallax install`. Root CI artifacts are test-signed and do not constitute a supported public release.

## Works with

Claude Code, Codex, Cursor, GitHub Copilot, Antigravity, Gemini CLI, Cline, Roo Code, Kilo, opencode, Qwen Code, Pi and Hermes Agent, plus any editor or terminal. An optional browser extension counts the time you spend testing your app on localhost.

After install, WakaTime editor plugins send their heartbeats to Parallax, and Parallax passes every heartbeat on to where they went before (Hackatime for most people). Editors that have no WakaTime or Hackatime plugin yet get Hackatime's, and `parallax uninstall` takes out only the plugins Parallax added.

## Privacy

Parallax sends validated timing/count metadata and keyed opaque project/file identities in newly captured events. Friendly project names stay in a private local map; `parallax projects` shows it to the owner. You can explicitly save a project label or GitHub repository link on the website. Your code, prompts, the agent's replies, window titles and tab addresses stay on your computer, and Parallax doesn't take screenshots.

- `parallax exclude <folder>` keeps a folder out completely.
- `parallax pause [30m|1h|2h|tomorrow]` pauses tracking, `parallax resume` starts it again.
- `parallax uninstall` removes Parallax and keeps what it saved on your computer.

## For programs

The read API retains compatibility where the privacy projection permits. A program key does not grant arbitrary private account/history access. Program review uses explicitly submitted scoped evidence; test your integration and agree the acceptance format before rollout. See the [pilot guide](../docs/pilot.md).

## License

AGPL-3.0

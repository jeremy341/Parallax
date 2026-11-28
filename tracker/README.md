# Parallax

Parallax tracks your focus time while you build with AI: writing prompts, reading what the agent did, fixing code and testing your app.

## Run locally

Build just the tracker and CLI from this directory. On Windows, start the daemon from PowerShell:

```powershell
cargo build --locked --release -p parallax-cli -p parallax-agent
Start-Process -FilePath .\target\release\parallaxd.exe -ArgumentList '--local' -WindowStyle Hidden
.\target\release\parallax.exe status
.\target\release\parallax.exe report
```

Local mode records foreground and input activity and uses the local log for reports. It leaves editor settings alone and skips account sync, automatic updates, and agent-history imports. Quit from the tray when you want to stop the daemon.

## Run with integrations

Start `parallaxd` without `--local` to use the agent log readers and configured editor and browser integrations. The default rule is V9. Run `parallax report --rule v8` to compare a day against the older rule.

With an account connected to a Parallax server, token stats can be enabled in account settings. Supported readers collect token counts and model names. Public token stats are a separate setting. The server's dashboard and project pages display the collected totals.

## Works with

Claude Code, Codex, Cursor, GitHub Copilot, Antigravity, Gemini CLI, Cline, Roo Code, Kilo, opencode, Qwen Code, Pi and Hermes Agent, plus any editor or terminal. An optional browser extension counts the time you spend testing your app on localhost.

With the optional editor integration configured, WakaTime editor plugins can send heartbeats to Parallax for relay. See the [install documentation](../site/src/content/docs/docs/install.md) for the changes that setup makes.

## Self-host for testing

The Docker Compose configuration runs PostgreSQL and the Parallax server on loopback. Copy `deploy/.env.example` to `deploy/.env`, choose a URL-safe database password, then run from this directory:

```sh
docker compose --env-file deploy/.env -f deploy/compose.yml up --build
```

The example uses mock sign-in only on localhost. Connect a test tracker with `parallax login --server http://127.0.0.1:8787`. Use Hack Club Auth and a matching `PUBLIC_URL` for a public server. Set `PARALLAX_DOWNLOADS_DIR` to the directory containing Parallax's signed release artifacts if you want the server to host downloads.

## Nest deployment

The [Nest setup](deploy/nest/README.md) connects the public domain, Hack Club Auth, tracker uploads, and the signed installers.

## Privacy

When account sync is configured and enabled, Parallax sends times, counts, project names and which files in a project you worked on. The tracker does not take screenshots.

- `parallax exclude <folder>` keeps a folder out completely.
- `parallax pause [30m|1h|2h|tomorrow]` pauses tracking, `parallax resume` starts it again.
- `parallax uninstall` removes Parallax and keeps what it saved on your computer.

## For programs

The read API follows Hackatime's public API, so if your program reads from Hackatime, you can switch to Parallax by changing the base URL.

## License

AGPL-3.0

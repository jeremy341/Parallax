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

Start `parallaxd` without `--local` to use the agent log readers and configured editor and browser integrations. The default rule is `parallax_1` ([docs/parallax-1.md](docs/parallax-1.md)). `parallax report` reads this computer's log only; a server counts all of a person's computers together, so its total can differ. Run `parallax report --rule v11`, `--rule v10` or `--rule v9` to compare a day against an older rule.

With an account connected to a Parallax server, token stats can be enabled in account settings. Supported readers collect token counts and model names. Public token stats are a separate setting. The server's dashboard and project pages display the collected totals.

## Works with

The tracker classifies common coding agents, editors and terminals. Its history readers include Claude Code, Codex, T3 Code, OpenCode, Antigravity, GitHub Copilot and Copilot CLI, Cursor, Cline, Roo Code, Kilo, Gemini CLI, Qwen Code, Pi and OMP, Hermes Agent, Junie, Warp, Command Code, Amp, Freebuff, Qoder CLI, Zed agent, Kimi Code, fx and Grok Build. Detection and project attribution depend on platform metadata and the history available from each tool. An optional browser extension can classify localhost tabs as testing; that category alone adds no time.

With the optional editor integration configured, WakaTime editor plugins can send heartbeats to Parallax for relay. See the [install documentation](../site/src/content/docs/docs/install.md) for the changes that setup makes.

## Self-host for testing

The Docker Compose configuration keeps PostgreSQL on its private network and publishes the Parallax server only on host loopback. Copy `deploy/.env.example` to `deploy/.env`, choose a URL-safe database password, and set the HCA credentials for an app registered with the matching `PUBLIC_URL/auth/callback`, then run from this directory:

```sh
docker compose --env-file deploy/.env -f deploy/compose.yml up --build
```

The Compose example uses Hack Club Auth. The mock provider accepts requests only from the server's own loopback interface, which Docker bridge networking does not provide to the browser. For mock sign-in, run the server natively with `BIND=127.0.0.1:8787`. Connect a tracker to the Compose server with `parallax login --server http://127.0.0.1:8787`. Set `PARALLAX_DOWNLOADS_DIR` to the directory containing Parallax's signed release artifacts if you want the server to host downloads.

## Nest deployment

The [Nest setup](deploy/nest/README.md) connects the public domain, Hack Club Auth, tracker uploads, and the signed installers.

## Privacy

When account sync is configured and enabled, Parallax sends times, counts, project names and file paths associated with your work. The tracker does not take screenshots. The desktop app can record your screen when you start it, and pictures of it leave your computer only if you turn on picture checks and send them yourself.

The server passes some of this on only when you ask it to in the dashboard: project names and times to your own Hackatime account, or your day's figures to you in Slack.

- `parallax exclude <folder>` keeps a folder out completely.
- `parallax pause [30m|1h|2h|tomorrow]` pauses tracking, `parallax resume` starts it again.
- `parallax uninstall` removes Parallax and keeps what it saved on your computer.

## Account activity

Signed-in users can read what happened to their own account at `GET /api/app/activity`: editor key creation and replacement, computers signed out at the device limit, project merges and splits, role changes, API tokens created or revoked, webhooks added or deleted, and program reads of their data, shown with the program's name. The feed is newest first. Pages hold up to 50 rows; pass `before` set to the previous response's `next_before` for the next page. The server reads only the actions listed in `crates/server/src/api/activity.rs`, with only the fields each one shows, so staff identities, review notes, trust changes and their reasons, IP addresses and key prefixes never appear. A staff review of your data shows once a day, as the date only, with no name. Trust changes are not shown.

Signed webhooks for device and day-summary events are described in [the server README](crates/server/README.md).

A server can also offer a Slack slash command; see [docs/slack.md](docs/slack.md).

## For programs

The read API follows Hackatime's public API, so if your program reads from Hackatime, you can switch to Parallax by changing the base URL.

### Personal read-only tokens

Signed in, you can make a token for your own scripts (`POST /api/app/tokens` with a name and an optional `expires_in_days`; list with `GET /api/app/tokens`; revoke with `POST /api/app/tokens/revoke`). The token starts with `pat_`, is shown once, and is stored only as a hash. You can have 10 live tokens at a time. These session endpoints take the browser's cookie and CSRF field, so a token can't create or revoke tokens.

A token works only as `Authorization: Bearer` on `GET` requests to the read API, and only for your own data (`/api/v1/users/my/...` or your username). It can't upload, change settings, open dashboard or staff pages, read the leaderboard, or read anyone else. Banned accounts' tokens stop working, and so do revoked or expired ones. Reads count against the same per-account limit as an editor key. Creating and revoking are recorded in the audit log as `api_token.create` and `api_token.revoke`, without the secret.

## License

AGPL-3.0

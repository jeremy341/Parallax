---
title: "Commands"
description: "Read logs, control the tracker, and connect an account."
---

`parallax --help` prints the usage text. The tables below also include a few commands that the usage text leaves out.

## Read your log

| Command | Does |
| --- | --- |
| `parallax report [--date YYYY-MM-DD]` | Counts one day from this computer's log. Defaults to today. Your account counts all computers together, so its total can differ |
| `parallax report --rule v7` | Counts with an [older rule](/docs/counting-rule/) |
| `parallax report --json` | Prints the result as JSON |
| `parallax report --json --spans [--rule v1, v3, v4, v5, v6, v7, v8, v9, v10, v11, or parallax_1] [--tune KEY=VALUE]` | Prints each counted stretch. Tuning requires a `--rule` of v6, v7, v8, v9, or v11. |
| `parallax verify [--date YYYY-MM-DD]` | Checks the [hash chain](/docs/event-log/#the-hash-chain) |
| `parallax verify-claim FILE --keys KEYS.json` | Checks a server's signed [claim](/docs/submissions/#claims) offline. `KEYS.json` is the server's `/api/v1/keys`, saved; `--key ID:KEY` also works |
| `parallax analyze [--days N] [--json] [--think-secs S] [DIR…]` | An older estimate made straight from agent session files. With no folder given, it reads Claude Code's session folders (`~/.claude/projects` and `~/.claude-work/projects`) when they exist. |

## Today and this week

These read the log on this computer. Your account counts all computers together, so its total can differ.

| Command | Does |
| --- | --- |
| `parallax today [--json]` | Today's counted time, by project |
| `parallax week [--json]` | This week from Monday: each day and each project |
| `parallax projects [--days N] [--json]` | Time by project over the last N days. Defaults to 7, up to 366 |
| `parallax statusline [--format "{today} {project}"]` | One line for a status bar or prompt. See below |

## AI plan meter

`parallax usage` shows, for each AI tool with logs on this computer, the tokens of today and of the running five-hour window, and what the window would reach at the same pace. `--json` prints the same.

- The counts come from the tools' own logs. Nothing is sent anywhere.
- The window is an estimate: it is taken to start with the first reply after the previous window ended, and to last five hours. Your provider may count differently.
- No plan limit is assumed. Where Codex logged its own limit figures, they are shown as Codex wrote them, with when it wrote them.
- Use from other computers is not in these logs. All folders count here, excluded ones too, since your plan counts them; no folder is named.

## Status bars, prompts and agents

`parallax statusline` reads one small file that `parallaxd` keeps, so it answers at once. It starts nothing and uses no network. It prints nothing when `parallaxd` is not running or tracking is off.

`--format` takes `{today}` (counted today), `{project}` (the project counted last), `{project_time}` (its time today) and `{state}` (`paused` during a pause). Excluded and hidden projects are not named.

For tmux, in `~/.tmux.conf`:

```tmux
set -g status-right "#(parallax statusline) "
```

For [Starship](https://starship.rs/config/#custom-commands), in `starship.toml`:

```toml
[custom.parallax]
command = "parallax statusline"
when = true
```

For [Claude Code's status line](https://code.claude.com/docs/en/statusline), in `~/.claude/settings.json`. `refreshInterval` is in seconds; without it the line changes only when Claude Code does something:

```json
{
  "statusLine": {
    "type": "command",
    "command": "parallax statusline --format \"{today} counted {project}\"",
    "refreshInterval": 60
  }
}
```

Claude Code shows the line only in folders you have trusted.

## Control tracking

| Command | Does |
| --- | --- |
| `parallaxd --local` | Starts local tracking without account or editor integration setup |
| `parallax exclude [PATH]` | Leaves a folder out. With no path, the current folder |
| `parallax exclude --list` | Lists excluded folders |
| `parallax exclude --remove PATH` | Records a folder again |
| `parallax pause [30m\|1h\|2h\|tomorrow]` | Pauses. Defaults to 30 minutes. Needs `parallaxd` running |
| `parallax resume` | Ends a timed pause. From another of your computers it ends the pause for [counting](/docs/exclude-and-pause/#pauses-and-several-computers) |
| `parallax programs on\|off\|delete` | Keeps [which programs were in front](/docs/privacy/#programs-in-front), on this computer only. Off by default |
| `parallax window-kinds on\|off` | Notes [what known windows are for](/docs/privacy/#what-windows-are-for). Off by default |
| `parallax window-kinds rule add program\|site NAME LABEL` | Your own rule: this program, or this site, is for that. The labels are `video`, `social`, `game`, `chat`, `debugging`, `code_review`, `deploying`, `planning`, `design`, `meeting` and `mail` |
| `parallax window-kinds rule list` | Lists your rules |
| `parallax window-kinds rule remove NUMBER` | Removes a rule |
| `parallax tracking on\|off` | Turns [tracking on or off on this computer](/docs/exclude-and-pause/#turn-tracking-off-or-on). Off persists across restarts |
| `parallax status` | Shows whether `parallaxd` is running, with today's time and anything keeping time from being counted |
| `parallax doctor` | Prints details to copy when asking for help. Read it before you share it |

### Is my time being counted?

`parallax status` and `parallax doctor` say what they find and what to do about it: a clock more than two minutes off the server's (when signed in), times in the last 14 days when `parallaxd` was not running while agent logs show prompts, a whole home folder or drive taken as one project, and uploads that are failing, since when. `parallax doctor` also lists each agent and editor with when it was last heard from. Times the tracker was not running are known from this version on.

Your own rules stay on your computer and work only while window kinds is on. Only the label is logged, as for the built-in lists, and no rule changes counted time. A site rule is applied by the Parallax browser extension, and the site's name stays in the browser.

## Note what a command was for

| Command | Does |
| --- | --- |
| `parallax run [--] <command> [args…]` | Runs the command as it is (same input, output, signals and exit code), then logs whether it was a test, build, lint or something else, whether it passed, and how long it took. Never the command or its output. No rule counts it |
| `parallax note "text"` | Writes a note or a plan into a file on this computer. The log gets only that a note was written |
| `parallax notes` | Lists your notes |
| `parallax notes delete <number>` | Deletes a note |

## Set up

| Command | Does |
| --- | --- |
| `parallax install [--no-login] [--keep-wakatime] [--server URL]` | See [Install and uninstall](/docs/install/) first |
| `parallax uninstall` | Removes Parallax and keeps your data |
| `parallax wakatime [on\|off]` | Checks, enables, or removes Parallax’s [editor heartbeat route](/docs/wakatime/) |
| `parallax hackatime` | Sets up Hackatime for WakaTime plugins |
| `parallax --version` | Prints the version |

## Account and updates

The hosted server is `https://parallax.dino.icu`. For a source build, pass its URL explicitly when linking a computer. Updates require a verified release for the computer’s platform; see [Install and uninstall](/docs/install/).

| Command | Does |
| --- | --- |
| `parallax login --server https://parallax.dino.icu` | Opens Hack Club sign-in and links this computer after approval |
| `parallax logout` | Disconnects this computer from Parallax sync |
| `parallax update [--check]` | Checks for and installs a release |

## macOS and Linux only

| Command | Does |
| --- | --- |
| `parallax hook` | Receives events from a hook |
| `parallax hooks print` | Prints the hook snippet |

## Environment variables

Behind a proxy, `parallax` and the tracker use `HTTPS_PROXY`, `HTTP_PROXY` and `NO_PROXY`, and on Windows and macOS the proxy set in system settings. SOCKS 4 and 5 proxies work when written as `socks4://` or `socks5://`. A Windows entry for SOCKS alone is not used, and the connection goes direct. Calls to this computer never use it. Automatic proxy scripts (PAC) are not read.

| Variable | Changes |
| --- | --- |
| `PARALLAX_DIR` | The data folder |
| `PARALLAX_SOCK` | The socket path |
| `PARALLAX_SERVER` | Overrides the default server address |
| `PARALLAX_OMP_SESSION_DIR` | Overrides where the Oh My Pi reader looks for local sessions |

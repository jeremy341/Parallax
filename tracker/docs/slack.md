# Slack

Off unless both settings below are set. It has been tested against a stand-in for Slack, not against a real Slack app.

## Set up

1. At <https://api.slack.com/apps>, create an app from a manifest and paste [slack-manifest.yml](slack-manifest.yml), with
   your server's address in place of `parallax.example.com`.
2. Install it to your workspace.
3. Set on the server, then restart it:

| Variable | Value |
| --- | --- |
| `PARALLAX_SLACK_SIGNING_SECRET` | Basic Information → Signing Secret |
| `PARALLAX_SLACK_BOT_TOKEN` | OAuth & Permissions → Bot User OAuth Token (`xoxb-…`) |

The token is for the one workspace the app is installed in. Slack has to be able to reach the server over HTTPS.

## Use

A person opens Settings → Slack in the dashboard, makes a code and types `/parallax link CODE` in Slack. A code works
once, for ten minutes.

| Command | What it does |
| --- | --- |
| `/parallax` | Today's counted time and goal progress |
| `/parallax daily on`, `off` | An evening summary, as a direct message |
| `/parallax unlink` | Removes the link |

Answers are ephemeral, so only the person who typed the command sees them. Nothing is posted to channels. The summary
goes after 21:00 in the account's time zone, once a day, on days with counted time. It lists the time and the goals,
with project names where a goal is for one project. No prompts, notes or check-ins are sent.

## What the server checks

Each command must carry Slack's `v0` signature over its time and body, be under five minutes old and not have been seen
before. Commands are limited per Slack account, link codes more tightly. If Slack says a person can't be reached, their
summary is turned off. If it refuses the app's token, summaries wait and the server logs a warning.

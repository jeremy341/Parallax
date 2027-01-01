# What competitors have that Parallax does not (2027-01-01)


Compared from their sites, docs and public repositories, and from our own code. Nothing of theirs was run.

Looked at: WakaTime, Wakapi, Code::Stats, Code Time (Software.com), CodeTime (codetime.dev), Ziit, Hakatime, Hackatime, Kairos (to v0.1.67), Lapse, Lookout, Hindsight, Breadcrumb (archived), ActivityWatch, Rize, RescueTime, Timing, Toggl Track, Clockify, Memtime, Timely, ManicTime, Super Productivity, ccusage, tokscale, Claude Code Usage Monitor. Codealike's site was down.

Size: S = under a day for one person, M = a few days, L = longer. Value is for a young programmer in Hack Club.

## Build

In order of value. None of these changes counted time.

On 2027-01-01 the owner narrowed Parallax to tracking coding time, showing it and letting programs read it. Rows marked
"left out" or "not built" say so. The hint about drifting is left out too: video, social, game and chat are window kinds
like the others.

| # | Feature | Who has it | Value | Size |
| --- | --- | --- | --- | --- |
| 1 | AI usage page: tokens and API-price cost by day, model, tool and project; cost per counted hour; what you pay against API value | [ccusage](https://github.com/ryoppippi/ccusage), [tokscale](https://github.com/junhoyeo/tokscale), [Kairos](https://github.com/hackclub/kairos/blob/f00f033/crates/server/templates/tokens.html), [Hindsight](https://github.com/hackclub/Hindsight/blob/668f012/docs/content/dashboard/usage.mdx) | High. The data is already collected, no page shows it | M |
| 2 | Friend boards: make a board, invite by link, today, week, month **Left out: owner does not want it.** | [WakaTime](https://wakatime.com/blog/24-private-leaderboards) (paid) | High | M |
| 3 | Year and month recap with a picture to save | [WakaTime](https://wakatime.com/blog/70-wakatime-2025-wrapped), [tokscale](https://github.com/junhoyeo/tokscale) | High | M |
| 4 | README cards: totals, languages, year heatmap | [github-readme-stats](https://github.com/anuraghazra/github-readme-stats#wakatime-stats-card), [Wakapi](https://github.com/muety/wakapi/blob/master/routes/api/activity.go), [Hackatime](https://github.com/hackclub/hackatime/blob/bbc9907/app/javascript/pages/Users/Settings/Badges.svelte) | High | M |
| 5 | Time in the terminal: `parallax today`, `week`, `projects`, and one line for status bars and agents | [wakatime-cli](https://github.com/wakatime/wakatime-cli/blob/develop/cmd/root.go), [ccusage](https://github.com/ryoppippi/ccusage/blob/main/docs/guide/statusline.md) | High | S |
| 6 | Today's time in the VS Code status bar and the browser popup | [WakaTime](https://github.com/wakatime/vscode-wakatime), [Code Time](https://github.com/swdotcom/swdc-vscode), [browser-wakatime](https://github.com/wakatime/browser-wakatime) | High | S |
| 7 | "Is my time being counted?": wrong clock, tracker was off, home folder as a project, last heard from each tool | [Kairos](https://github.com/hackclub/kairos/blob/f00f033/crates/server/templates/me.html), [Hackatime](https://github.com/hackclub/hackatime/blob/bbc9907/app/mailers/project_detection_mailer.rb), [WakaTime](https://wakatime.com/faq) | High. Lost time is the worst thing a tracker does | M |
| 8 | Devlog snapshots: one button keeps a picture, the branch, the commit and a note, on this computer **Left out: owner does not want it.** | [Hindsight](https://github.com/hackclub/Hindsight/blob/668f012/docs/content/dashboard/snapshots.mdx) | High | M |
| 9 | Milestones and levels, overall and per language; streak tiers **Left out: owner does not want it.** | [Code::Stats](https://codestats.net/api-docs), [Hindsight](https://github.com/hackclub/Hindsight/blob/668f012/docs/content/dashboard/index.mdx) | Medium-high | M |
| 10 | Better goals: history of hits and misses, days off, monthly, per language | [WakaTime](https://wakatime.com/developers), [Hackatime](https://github.com/hackclub/hackatime/blob/bbc9907/app/models/goal.rb) | Medium-high | M |
| 11 | Focus timer: countdown, Pomodoro, count up; optional hint when a game or video is in front **Left out: owner does not want it.** | [Super Productivity](https://github.com/super-productivity/super-productivity/blob/master/docs/wiki/4.15-Timers-and-Focus-Mode.md), [Rize](https://docs.rize.io/focus/focus-page), [RescueTime](https://www.rescuetime.com/features) | Medium-high | M |
| 12 | Alerts on the computer, each off until turned on: daily target reached, break reminder, summary of the day, tracker stopped **Left out: owner does not want it, except the warning that time is not counted.** | [aw-notify](https://github.com/ActivityWatch/aw-notify-rs), [Super Productivity](https://github.com/super-productivity/super-productivity/blob/master/docs/wiki/4.16-Break-Reminders.md), [Timing](https://timingapp.com/help/settings) | Medium-high | M |
| 13 | Longest focus stretches **Left out: owner does not want it.** | [Code::Stats](https://gitlab.com/code-stats/code-stats/-/blob/master/lib/code_stats/user/flow/flow.ex), [Rize](https://docs.rize.io/focus/focus-metrics) | Medium | S |
| 14 | Leaderboards for this month and per language; find a person | [WakaTime](https://wakatime.com/leaders), [Wakapi](https://github.com/muety/wakapi/blob/master/views/leaderboard.tpl.html) | Medium | M |
| 15 | Time per commit, and per branch where an editor plugin reported one | [WakaTime](https://wakatime.com/integrations), [ManicTime](https://www.manictime.com/features/specialized-automatic-tracking) | Medium | M |
| 16 | Project tags, colour and a short description **Colour and description: left out: owner does not want it.** | [Wakapi](https://github.com/muety/wakapi/blob/master/views/settings.tpl.html), [WakaTime](https://wakatime.com/blog/54-custom-project-colors), [CodeTime](https://codetime.dev/openapi.json) | Medium | M |
| 17 | Share one project by link without a public profile; social links; choose what the profile shows | [Hackatime](https://github.com/hackclub/hackatime/blob/bbc9907/app/controllers/my/project_repo_mappings_controller.rb), [Wakapi](https://github.com/muety/wakapi/blob/master/views/settings.tpl.html) | Medium | M |
| 18 | Daily and weekly summary to your own Discord or Slack webhook; screens for webhooks, API tokens and the account log **Discord or Slack summaries: not built: owner stopped new features.** | [WakaTime](https://wakatime.com/integrations), [Rize](https://rize.io/pricing) | Medium. Our server has most of it, no screen does | M |
| 19 | Delete a day, a range or one project | [WakaTime](https://wakatime.com/faq), [ActivityWatch](https://docs.activitywatch.net/en/latest/features/filtering-data.html) | Medium. People should control their data | M |
| 20 | CSV export and a private calendar feed (.ics) **Not built: owner stopped new features.** | [Code::Stats](https://codestats.net/api-docs), [CodeTime](https://codetime.dev/openapi.json), [ActivityWatch](https://docs.activitywatch.net/en/latest/features/exporting-data.html) | Medium | S |
| 21 | Notes about time away ("soldering, 1 h"), shown apart and never counted **Left out: owner does not want it.** | [Timing](https://timingapp.com/help/time-entries), [RescueTime](https://www.rescuetime.com/features), [Toggl](https://support.toggl.com/toggl-track-desktop-app-for-windows) | Medium | M |
| 22 | Import a WakaTime or Wakapi export file, shown beside counted time, never counted **Not built: owner stopped new features.** | [Hackatime](https://github.com/hackclub/hackatime/blob/bbc9907/app/javascript/pages/Users/Settings/components/ImportsCard.svelte), [Wakapi](https://github.com/muety/wakapi#wakatime-integration) | Medium | M |
| 23 | Website: live updates, previous period in Trends, language colours, time per computer, theme switch, command palette and shortcuts, install as an app **Command palette and shortcuts, install as an app: left out: owner does not want it.** | [Code::Stats](https://gitlab.com/code-stats/code-stats/-/tree/master/lib/code_stats_web/profile_live), [WakaTime](https://wakatime.com/faq), [Hackatime](https://github.com/hackclub/hackatime/blob/bbc9907/app/javascript/pages/Users/Settings/Appearance.svelte), [Super Productivity](https://github.com/super-productivity/super-productivity) | Medium | M |
| 24 | Desktop app: week page, day timeline with notes, search over all days, small floating timer, pause shortcut **Notes, search over all days, floating timer: left out: owner does not want it.** | [Rize](https://docs.rize.io/desktop-widget/use-desktop-widget), [ManicTime](https://docs.manictime.com/win-client/searching), [Toggl](https://support.toggl.com/toggl-track-desktop-app-for-windows) | Medium | L |
| 25 | AI plan meter: use in the running 5-hour window, and Codex's own limit figures where its log has them **Left out: owner does not want it.** | [Usage Monitor](https://github.com/Maciek-roboblog/Claude-Code-Usage-Monitor), [ccusage](https://github.com/ryoppippi/ccusage/blob/main/docs/guide/blocks-reports.md) | Medium. Always marked as an estimate | M |
| 26 | Your own rules for window labels **Left out: owner does not want it.** | [ActivityWatch](https://docs.activitywatch.net/en/latest/features/categorization.html), [WakaTime](https://wakatime.com/developers) | Medium | M |
| 27 | Tray: today's top three projects | [Kairos](https://github.com/hackclub/kairos/tree/f00f033/crates/agent/src/tray) | Low-medium | S |
| 28 | Guides for Godot, Blender, Figma, Roblox Studio, KiCad, Unity, Arduino and others, through the Hackatime plugins | [Hackatime](https://github.com/hackclub/hackatime/tree/bbc9907/docs/editors) | Medium | S |
| 29 | Cheers in a Slack channel for each hour, per channel and per person opt-in, with a channel board **Not built: owner stopped new features.** | [Hackatime](https://github.com/hackclub/hackatime/blob/bbc9907/app/jobs/sailors_log_notify_job.rb) | Medium. Uses the Slack app the server already supports, tested against a fake Slack only | M |
| 30 | Time-lapse from a kept recording, saved on this computer | [Lapse](https://github.com/hackclub/lapse/blob/1853b1f/README.md), [Kairos](https://github.com/hackclub/kairos/blob/f00f033/README.md) | Medium | M |

## Blocked

| Feature | Who has it | What is missing |
| --- | --- | --- |
| Summary emails | [WakaTime](https://wakatime.com/pricing), [Wakapi](https://github.com/muety/wakapi/blob/master/views/mail/report.tpl.html), [Hackatime](https://github.com/hackclub/hackatime/blob/bbc9907/app/mailers/weekly_summary_mailer.rb) | A mail service and a sending address. A webhook can send the same figures |
| Slack status ("2h on mygame") | [Hackatime](https://github.com/hackclub/hackatime/blob/bbc9907/app/models/user.rb) | A Slack app with permission to change each person's status |
| Discord presence | [Hackatime Desktop](https://github.com/hackclub/hackatime-desktop/blob/832a610/src-tauri/src/discord_rpc.rs) | A Discord application id |
| Time per pull request or issue | [WakaTime](https://wakatime.com/integrations) | A GitHub app |
| Google and Microsoft calendar, Zoom | [WakaTime](https://wakatime.com/integrations) | API credentials for each |
| Phone and watch apps, phone screen time | [CodeTime](https://codetime.dev/en), [Timing](https://timingapp.com/help/screen-time) | Developer accounts, store listings and devices. |
| Who is coding now | [Hackatime](https://github.com/hackclub/hackatime/blob/bbc9907/app/javascript/components/CurrentlyHackingPanel.svelte) | The owner's answer: it shows when young people are at their computer |
| Agents on a server over SSH or mosh | [Kairos](https://github.com/hackclub/kairos/blob/f00f033/crates/agent/src) | A real server to try it on, and a decision: it makes prompts count that do not count now (`tracker/docs/remote.md`) |
| Shared time-lapses with a page | [Lapse](https://lapse.hackclub.com), [Lookout](https://lookout.hackclub.com) | Video storage, and someone to handle reports about what young people upload |
| Godot addon put into your projects for you | [Kairos](https://github.com/hackclub/kairos/blob/f00f033/crates/agent/src/godot.rs) | A real Godot project to try it on; it also writes into people's projects. The guide (28) covers it by hand |

## Left out

| Feature | Who has it | Why |
| --- | --- | --- |
| Summaries, labels and suggestions by an AI model; an MCP server | [Rize](https://rize.io/features/productivity), [Timing](https://timingapp.com/help/ai-summaries), [Hindsight](https://github.com/hackclub/Hindsight/blob/668f012/docs/content/dashboard/recaps.mdx) | The bounty and the owner rule out AI models; the MCP server was already turned down |
| Screenshots for a manager, team dashboards, student watch lists, file experts | [WakaTime](https://wakatime.com/education), [ManicTime](https://www.manictime.com/features) | Watching people |
| File names, full addresses, window titles on the server | [WakaTime](https://wakatime.com/developers), [Kairos](https://github.com/hackclub/kairos/blob/f00f033/crates/server/src/web/project.rs) | Parallax promises not to send them, so there is no time per file either |
| Country boards, city, "hireable" | [WakaTime](https://wakatime.com/leaders), [Hackatime](https://github.com/hackclub/hackatime/blob/bbc9907/app/controllers/leaderboards_controller.rb) | Asks young people where they live |
| Changing counted time by hand, rules that rewrite it, longest gap that counts | [WakaTime](https://wakatime.com/faq) | How time is counted stays as it is. Deleting (19) is there |
| Writing score, "how well you steer", focus score, programmer class | [Hindsight](https://github.com/hackclub/Hindsight/blob/668f012/docs/content/dashboard/index.mdx), [Rize](https://docs.rize.io/getting-started/faq) | One number that judges a person, from weak signals |
| Blocking apps and sites, focus music | [RescueTime](https://www.rescuetime.com/features), [Rize](https://docs.rize.io/distraction-blocker/use-distraction-blocker) | Needs deep system rights or music licences |
| Public feed, comments, chat | [Lapse](https://github.com/hackclub/lapse/blob/1853b1f/packages/api/src/contracts/global.ts) | Needs moderators |
| Camera and browser recording | [Lookout](https://github.com/hackclub/lookout/blob/b4e3b7d/docs/integration.md) | Lookout does this for programs already; a camera on young people needs its own decision |
| Own plugins for JetBrains, Vim, Sublime, Xcode | [Hindsight](https://github.com/hackclub/Hindsight/tree/668f012/adapters) | WakaTime's and Hackatime's plugins already send to Parallax |
| Site-wide averages | [WakaTime](https://wakatime.com/developers), [Code Time](https://github.com/swdotcom/swdc-vscode) | With few users an average can point to one person |
| Translations | [waka-readme-stats](https://github.com/anmol098/waka-readme-stats) | Needs people who speak the languages to check them |
| Invoices, pay rates, team KPIs, Prometheus | [WakaTime](https://wakatime.com/invoicing), [Software.com](https://www.software.com/pricing), [Wakapi](https://github.com/muety/wakapi#prometheus-export) | Not for this audience |

## Already there

Streaks, year calendar, hour and weekday charts, project badges, goals, weekly recap, day replay, merging and archiving projects, Hackatime import and send-back, offline queue, several computers counted together, window labels, excluded folders, screen recording with cuts, JSON export, public profile, programs API.

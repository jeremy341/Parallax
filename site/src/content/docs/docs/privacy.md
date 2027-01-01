---
title: "Privacy"
description: "What goes into the log, what never does, and where it goes."
---

## In the log

- Times of events.
- The class of the front window, and the fixed name of a recognized agent app: the window's, or the one a prompt was typed in.
- Project names.
- Paths of saved, edited and committed files, relative to the project.
- Line counts, commit ids and git's commit dates.
- Word counts for prompts, answers and replies, plus counts describing how a prompt was laid out.
- Model and agent names where the agent's log has them, and session ids.
- Receipts the server gives for uploads: its time, the server's number for your computer, how far the log had got, a random value and a signature. They go back up with the log.
- Whether the computer is a virtual machine (which kind of hypervisor: VMware, KVM and so on) and whether it is being used remotely (RDP, VNC or SSH), at start and when that changes. Nothing else about the machine.
- When an agent works on a prompt no person sent (another agent, a schedule, a script or the agent itself began the turn), the times it started and finished, with the session and project. No text and no counts. A folder where only such turns ran is in the log, and so in your project list, because of them.
- Which seconds had input (keyboard and mouse together, not actual keys).
- For supported T3 Code installs, a completed reply marker with a project and time, not message text, titles, IDs, or file content. The reader opens the local database read-only. Reading estimates can use already-recorded relative file paths; no new tab history is collected.
- If **Note quiet Markdown reading** is enabled, a project-scoped document fingerprint may be recorded. The title and filename are not stored.
- When a supported agent log records an answer, its type, timing, and word counts may be stored; the answer text is not.
- With the optional extension documentation context enabled, a coarse `docs` class. The URL, title and page text stay in the browser.
- With the editor plugin or that extension option, the [numbers and codes](#text-on-screen) for the parts of a file or page on screen.
- When input came back after the computer had gone idle while the screen stayed unlocked and the computer awake: the time of the last input before that.
- If you turn it on, [what known windows are for](#what-windows-are-for): one word from a fixed list.

:::note
Project names and file paths can reveal what you are working on. Treat the log as private.
:::

## Not in the log

- Your code.
- The text of your prompts or of the agent's replies.
- Window titles, web addresses, site names and program names.
- Screenshots or recordings.

The tracker reads agents' own log files to get its counts. It does not copy the text into its log.

## What windows are for

Off until you turn it on, in the desktop app's Privacy settings or with `parallax window-kinds on`. The tracker then notes
whether the window in front is a `video`, `social`, `game`, `chat`, `debugging`, `code_review`, `deploying`, `planning`,
`design`, `meeting` or `mail` window.

- It is decided on your computer by fixed lists: the program, the end of a browser window's title, or, with the browser
  extension, the site's host name, which stays in the browser.
- Only that word and the time are logged, and uploaded with the rest of the log. A window on no list gets nothing.
- Nothing is noted while paused, with tracking off, or for an excluded folder's window.
- It changes no time. Turning it off stops new entries; what was noted before stays.
- A private or incognito window gets nothing when its title says it is one. **Chrome and Chromium window titles do not**, nor
  does Firefox set to always browse privately, and Brave has not been checked,
  so such a window whose title ends like a listed site's, a YouTube video say, is noted as one.

## Programs in front

Off until you turn it on, in the desktop app's Privacy settings or with `parallax programs on`. Your computer then keeps, per hour, the names of the programs that were in front, for how long, and the project where known, so the desktop app can show them. No window titles or addresses. It is never uploaded, is deleted after 90 days, and you can delete it at any time.

## The editor plugin

Parallax's plugin for VS Code and editors built on it is optional. With it, the log also gets, per project: that the
focused editor window showed it while you were using it, and for each save the file's path, its language, how many lines
you typed and how many changed any other way. The plugin looks at the size and position of each change to tell these
apart and keeps no text. When you look through a diff, the log gets how long and how many changed lines came on screen;
the two sides are compared inside the editor. It talks only to the tracker on your computer, which keeps nothing from excluded folders, or
while paused or with tracking off.

It also reports which parts of the file in front are on screen, for [text on screen](#text-on-screen).

## Text on screen

So that reading a file or a documentation page can count, the log gets which parts of it were on screen: for each, a
code and a number of words, and whether it was in an editor or a documentation page. No text, path, title or address.

- The code is 16 characters made from a secret kept on your computer and which part of which file or page it is. The
  same part gets the same code each time on that computer. Someone who reads the log cannot turn it back into a name.
- The editor plugin counts the words in blocks of 10 lines. It leaves out blocks with lines that changed while the editor
  was open.
- The browser extension cuts a page into parts of about 50 words and rounds each count down to fives. It does this only with
  [documentation context](#optional-documentation-context) on and access to the listed sites allowed.

These numbers and codes are uploaded to Parallax with the rest of the log. Programs and their reviewers are not shown
them. Your own [data export](/app/settings/) has the whole log, these included.

## Test, build and lint runs

`parallax run -- <command>`, and the editor plugin when a task ends, log for that project: the kind (test, build, lint or
other, from a fixed list of known tools), whether it passed, failed or was stopped, how long it took, and for a task
which editor ran it. The command,
its arguments, the task's name and everything it printed stay where they were.

## Picture checks

A picture check is a request for pictures of your screen. It is not one of the automatic checks on a
[program](/docs/submissions/) can read, which only look at what was already recorded.

Pictures are never part of the log. The only pictures that ever leave your computer are ones you choose to send for a
picture check. Picture checks are **off by default** and need a server that allows them. The desktop app has them on its
Recording page, and they are turned on there.

The pictures come from the desktop app's screen recorder, which is off until you pick a screen or window and press
Start. What it takes stays on your computer, encrypted for your account. Where it works:

- **Windows:** yes.
- **Linux on X11:** written, never run, and it cannot be turned on. It will need a compositing window manager, logind and a keyring with a password.
  On desktops that draw their own notifications and window previews, as GNOME and KDE do, only single windows will be
  recorded.
- **Linux on Wayland:** no. An app there cannot see which windows are on a shared screen, so it could not keep private
  programs out of the pictures.
- **macOS:** written, never run, and it cannot be turned on.

With them on, the server can ask for pictures of a few short stretches of your counted time, at most 30 minutes each.
You can cut or cover parts before sending, and what you cut is not uploaded. Parallax staff get them. A program you let
review your work can also fetch the ones taken while you worked on a project you haven't hidden, now or later (also one
you connect afterwards), and can keep copies, also after you disconnect it. Your account activity says when anyone looks.
You can take pictures back until it is
answered. They are deleted
30 days after an answer, 60 days after sending if nobody answered, and at the due date if never sent. They are stored on
the server without extra encryption.

## Programs

A [program](/docs/submissions/) reads only what you allow it, and reviews in its own tool. Parallax keeps no decision
about your work and is not told the program's. Removing the program in Settings stops the reading at once.

When a program asks for a claim, the server keeps a signed copy of what the record showed: the counted stretches with
their project names, the totals per day, how far each computer's log had got with its latest receipt, and how much was
uploaded late. It does not change afterwards, also if your counted time does or you hide a project later. The program can
read it only while it stays connected and none of its projects is hidden.

Older servers had a review desk inside Parallax. What was stored there (submissions, decisions, program bans and
reviewers' notes) is still in the database and nothing serves it, except that [your data export](/app/settings/) keeps
your submissions, final decisions and bans, and their signed claims stay yours.

### What a program's server can fetch

Parallax has no page where you pick projects or send work in: you do that on the program's own site. When you allow a
program to review your work, you allow it your whole record. It covers **all your projects except hidden ones, for any
dates**: past ones, and later ones while it stays connected. The program's own server can fetch:

- your counted time, and your timeline: when you worked, on which project, the kind of work, agent runtime, input seen
  and late uploads. Computers are numbers, not names;
- what the checks found;
- the pictures you pressed Send on for a [picture check](#picture-checks), from a tracker that says so before you send,
  if they were taken while that computer was counting a project you haven't hidden. Your tracker asks first; a program
  cannot ask for pictures;
- signed claims: a frozen copy of the record it asked for;
- totals of how much counted time had a video, social, game or chat window in front, and how much had a window of a
  known kind at all, if you have window kinds on. Never when, or which site. A video can be a tutorial and a chat can be
  about the work;
- your username, name, time zone, join date and number of computers, and whether one was a virtual machine or used
  remotely.

**It can keep copies**, also after you remove it. It never gets the text of your prompts or check-ins, file
contents, or commits. If you gave a program review before it covered your whole record, it can fetch none of this until
you approve it again on the same page.

## Optional documentation context

This experimental option is not part of the standard install. In a development build of the browser add-on, the switch is **off by default**. To opt in, open its popup and check **Include documentation-tab context**. Uncheck it to stop future documentation classification. The choice is local to that browser profile; [dashboard Settings → Time tracking](/app/settings/#tracking) explains where to find it but cannot switch it on remotely.

On the listed documentation sites (docs.rs, doc.rust-lang.org, developer.mozilla.org, learn.microsoft.com, docs.python.org, developer.apple.com and docs.github.com), the extension labels the active tab as `docs`. It does not send the URL, hostname, title, or page contents. The current counting rule counts your input there only when you worked in a project during the 5 minutes before.

When you turn the option on, your browser also asks for access to those sites, over `https` only. If you allow it, the number of words on screen and a scrambled code for which part it is go to the Parallax app on your computer ([text on screen](#text-on-screen)). If you refuse, you still get the `docs` label, without words. Private and incognito windows are never read. Turning the option off removes the access. If you had the option on before this was added, no words are sent until you press **Allow word counts** in the popup. Localhost testing is separate. This option is not screen recording or general browsing telemetry.

## Optional Markdown reading

Open [Dashboard Settings → Time tracking](/app/settings/#tracking) and turn on **Note quiet Markdown reading**. The current counting rule does not count it; it can show up as **Reading or thinking to review**, and V10 can count it. It defaults to off, is account-wide, and requires a linked device running a compatible tracker. No new editor extension is needed. Turning it on can take about five minutes to reach a device, and reading before it does is not noted. Turning it off takes up to about 30 seconds. If a device cannot refresh the setting, it stops collecting this evidence; changing the option does not erase earlier activity.

The native foreground observer looks only for a Markdown filename in the identified editor window and project. It keeps a project-scoped fingerprint only when it matches one recent, already-recorded agent edit. It keeps neither the raw title nor the filename from the window. Fingerprints are not anonymous and can sync as normal tracking metadata. It does not capture text, screens, selections, keys, or mouse coordinates. The estimate needs input before and after the gap and skips ambiguous names, missing window metadata, and projects with relevant exclusions. An editor that does not expose which document is active cannot supply this evidence, and a title does not show every split-pane or sidebar focus change.

## Keeping a folder out

[`parallax exclude`](/docs/exclude-and-pause/) leaves a folder out from then on. What was recorded before stays.

## Deleting history

**Settings → Delete history** removes some days, or one project, for good. It shows what would go first. Counted time,
totals, streaks and the leaderboard go down, and it stays deleted when your computers upload again or you import from
Hackatime. Programs that already read your record keep their copy, and Hackatime keeps what was already sent to it.

## Where it goes

- **Local mode:** [tracking in local mode](/docs/first-look/#start-local-tracking) keeps your log on your computer and skips account sync.
- **Linked computers:** if you connect your tracker to an account, it sends batches of recorded events to the Parallax server you linked, normally `https://parallax.dino.icu`. The [dashboard](/app/) uses this data to show your activity. Keep in mind that project names, relative file paths, and activity times can be sensitive even without code or prompt text.
- **Visibility:** sharing a profile is separate from signing in or linking a computer. The signed-in [leaderboard](/app/leaderboard/) includes only public profiles. Use [Settings](/app/settings/) to control profile visibility, choose what your profile shows and manage linked computers. A public profile also offers [README cards](/docs/goals-badges-replay/#readme-cards).
- **One project by link:** off until you make the link on the project's page. Anyone with the address sees that project's name, counted time by day, languages and last active day. Turn it off there, or hide the project.
- **Connected apps:** a program can ask to connect to your account. Nothing is shared until you press **Authorize**, and the page says what it asks for: your profile (username, account number, name, email, Slack ID and trust level), your hours (every stretch of counted time with its start and end, when your editor plugins reported work and in which editor, your projects with their repository and languages, kinds of work, agent runtime, your streak and your trust level, also if your profile is private), or review of your work, which only a verified program can ask for (your whole record: all projects except hidden ones, for any dates, with your time, timeline, check results, window totals and sent pictures, which it can keep copies of). Hidden projects are not named, and it cannot change your record. Access lasts while the program keeps using it, and ends by itself after 90 days without a read. An app you already allowed can sign you in again without asking, if it asks for nothing more at the same address. Remove one in [Settings → Connected apps](/app/settings/#apps) and it ends at once. Parallax can't control what a program does with what it has already read.
- **Trust level:** as on Hackatime, anyone can see the trust level of any account, private ones too.
- **Desktop app updates:** on Windows the desktop app asks GitHub for a newer version shortly after it starts and every six hours, and downloads it from there. It sends nothing from your log; GitHub sees the request and your address, as with any download.
- **WakaTime heartbeats:** if your editor plugins are pointed at Parallax, each heartbeat is passed on to where it went before, such as Hackatime. See [WakaTime and Hackatime](/docs/wakatime/).
- **Token stats:** if you connect an account, you can opt in to token totals in [Settings](/settings). Supported readers report token counts and model names without prompt text. Counts that [another tool's plug-in](/docs/agents/#token-counts-from-other-tools) writes on your computer are sent the same way, marked self-reported. Sharing those totals on your public profile is a separate choice. Local mode skips token collection and upload.

## On a shared computer

On macOS and Linux, the data folder is set so that only your account can open it. On Windows it sits inside your local application data folder.

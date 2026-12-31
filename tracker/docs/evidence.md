# Evidence the counting rule can use

What Parallax's editor plugin and commands add to the log, how far to trust it, and how a rule could use it. No rule
counts the new kinds yet. All of it is content-free.

All of it reaches `parallaxd` over the signed local API (`POST /v1/evidence`), which needs the secret in
`local-api.secret`. A program running as the same user can read that file, so this is no stronger than the log itself:
it stops web pages and other accounts, not the person.

## Saves and focus from the Parallax editor plugin

These are `heartbeat` events with `category: "parallax"`, so no new kind is needed.

- `write: true`, with a `path`: a save. `human_lines` is how many lines were typed (added, changed or removed),
  `ai_lines` is every other line the save changed, **whoever changed it**: an agent, a formatter, a paste, a completion.
  Read `ai_lines` from this plugin as "not by hand", not as "written by AI". A save with `human_lines: 0` and lines in
  `ai_lines` already proves nothing under `parallax_1`.
- `write: false`, no `path`: the focused window showed this project and was in use.

While the plugin reports a project (last heard within 5 minutes), `parallaxd` records a VS Code family WakaTime plugin's
heartbeats for it with `write: false` and no `human_lines`, since that plugin cannot tell an agent's save from a typed
one. What is passed on to Hackatime is unchanged. Before the plugin's first report they are recorded as they came.

On the server they are also rows in `heartbeats`. The category keeps them out of the Hackatime-style total of gaps
between `coding` heartbeats; a reviewer's heartbeat count and its gap figure do include them.

Errs towards missing work: see "What counts as typed" in [the plugin's README](../editors/vscode/README.md). It can be
fooled by a program typing single characters at the cursor through VS Code's `type` command.

## Text on screen (`screen_text`, `back`)

Which parts of a file or docs page are in front, and whether the computer stayed unlocked and awake across an idle
stretch. See [screen-reading.md](screen-reading.md).

## Diff reviews (`diff_review`)

`project`, `seconds`, `lines`. A diff was in front in a focused window and was scrolled or selected in. The stretch ends
at `ts`; `seconds` is its length with every gap without scrolling or selecting counted as 60 s at most, so it can be
shorter than the wall time, never longer. `lines` counts changed lines that were on screen. An extension scrolling the
diff looks like a person, so it is not proof on its own.

A rule could count a stretch when the computer also had input during it (`present`) and no agent's window was in front,
capped at a reading rate so that 4 changed lines do not earn an hour: for example at most `30 s + lines x 3 s`, and never
a second that input or words already count. `seconds` with `lines: 0` is a diff too large to compare, or a side that
could not be read.

## Test, build and lint runs (`tool_run`)

`project`, `tool` (`test`, `build`, `lint`, `other`), `exit` (`ok`, `failed`, `stopped`), `seconds` ending at `ts`, and
`editor` when an editor task ran it (none for `parallax run`). The kind comes from a fixed list in
`crates/cli/src/run.rs`, or for a task from its Test/Build group or plain name. A task that runs `parallax run` is
reported twice. Test Explorer results are not collected: VS Code's API for reading them is still proposed.

It says nothing about who started it: agents run tests all the time. A rule could use it only next to the person's own
input, for example to treat terminal time around a run they started (input in a terminal window in the seconds before
the run began) as work on that project, or to give the minute after a failed run to reading it when there is input. It
should never count the run's own length.

## Notes (`note`)

Only `ts`: the person wrote a note with `parallax note`. The text stays in `notes.jsonl` and is never uploaded. It shows
someone at a command line, or a program acting as them: agents can run the command too. At most a rule could treat it
like input at that second.

## One thing to watch

`agent_turns` runs a turn with no reply "as far as the log goes", and any event moves that end, these included (as
heartbeats and `present` already do), so the agent runtime figure can get longer. Counted time can't: `parallax_1` leaves
the kinds of `Kind::is_aside` out of how far a log goes. A new kind that is only evidence belongs there.

## Dictation: planned, nothing collected

What was wanted: that the person spoke a prompt, so words that arrive with no key presses can be taken as their own.
Nothing content-free says that reliably today. Looked into on 2026-12-31, without recording any audio:

| System | What can be seen | Why it is not enough |
| --- | --- | --- |
| Windows voice typing (Win+H) | No documented API says it is listening. Old SAPI pages name a text-services compartment (`GUID_COMPARTMENT_SPEECH_DICTATIONSTAT`); not tried, and voice typing is not known to set it | Unproven |
| Windows, apps such as Wispr Flow | `HKCU\...\CapabilityAccessManager\ConsentStore\microphone` keeps each app's last microphone start and stop (a stop of 0 while in use). Community documented, not by Microsoft | Says an app held the microphone, not that words were dictated or where. Only the last use is kept. On the one computer checked there was no entry for voice typing or Wispr Flow, so it is not known what either writes |
| macOS | From 14.4, Core Audio says which process has audio input running | Nothing found says how system Dictation shows up there, or tells it from a call. Needs a Mac to test |
| Linux | PipeWire and PulseAudio list the programs recording | As above, and there is no one dictation program |

The key combination that starts dictation is not seen either: Parallax records that there was input, never which key.

If it is built, the honest form is: "a dictation app you named was using the microphone for N seconds", an opt-in,
recorded as evidence and never as words. It first needs trying on each system with the real apps, including whether an
app keeps the microphone open while idle. Until then dictation earns what it does now: the prompt's words.

Sources: [ConsentStore notes](https://windowsir.blogspot.com/2020/06/plugin-spotlight-consentstore.html),
[Microsoft Q&A on Win+H status](https://learn.microsoft.com/en-us/answers/questions/1611117/how-to-get-system-win-h-voice-input-status-result),
[speech recognition constants](https://msdn.microsoft.com/en-us/library/ms629029.aspx),
[`kAudioProcessPropertyIsRunningInput`](https://developer.apple.com/documentation/coreaudio/kaudioprocesspropertyisrunninginput).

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

Errs towards missing work: see "What counts as typed" in [the plugin's README](../editors/vscode/README.md). It can be
fooled by a program typing single characters at the cursor through VS Code's `type` command.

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
heartbeats and `present` already do). A rule that wants evidence to change nothing should leave these kinds out of that.

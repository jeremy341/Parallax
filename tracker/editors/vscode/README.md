# Parallax for VS Code

For VS Code and editors built on it (VSCodium, Cursor, Windsurf). It tells the Parallax tracker **on this computer**:

- which workspace folder the focused window shows, while you are using it;
- that a file was saved, its path and language, how many of its lines you typed and how many changed any other way;
- that you looked through a diff (the source control view, a pull request, anything opened as one): for how long, and how
  many of its changed lines came on screen. It compares the two sides in memory and sends only those two numbers. This is
  kept as evidence and no rule counts it;
- that a task ran (test, build, lint or other), whether it passed, and how long it took. Not its name or command.
  Test results from the Test Explorer are not seen: VS Code does not yet give those to published extensions;
- which parts of the file in front are on screen: its path, each part's number and how many words it holds.

It looks at text only inside the editor: what a change inserted, to tell a keystroke from anything else, the two sides of
a diff, to count changed lines, and the lines on screen, to count their words. None of the text is kept or sent. It sends
nothing online and opens no port. It talks to `parallaxd` on `127.0.0.1` with the same signed calls the `parallax`
command uses. `parallaxd` keeps nothing from excluded folders, or while paused or with tracking off.

## In the status bar

Today's counted time on this computer, asked from `parallaxd`. The tooltip adds the time of the project in front;
an excluded folder or a hidden project has none. A click opens your dashboard. It is hidden while `parallaxd` is not running, and the
setting `parallax.statusBar` turns it off.

Commands, from the command palette: **Parallax: Open dashboard**, **Parallax: Pause for 30 minutes** and **Parallax:
Resume tracking**.

## What counts as typed

A change is typed only when all of these hold: the window is focused and the file is the one in front; it is one key's
worth of text (a character, a bracket pair, Enter, Tab) at the cursor; and VS Code reports that the keyboard moved the
cursor. Backspace and Delete count when they take at most 8 characters beside the cursor, or exactly what you had
selected. Everything else is "not by hand": pastes, accepted completions and snippets, formatting, refactors, undo and
redo, agents, git, and anything changed outside the editor.

So some real work is missed: pasting, accepting completions, deleting a whole line or a word longer than 8 characters
with a shortcut, forward Delete, and input methods that insert several characters at once. A program that types single
characters at your cursor through VS Code's own typing command cannot be told from you.

## Text on screen

This is so that reading a file can count. The file is cut into blocks of 10 lines. A block is on screen when at least
half of its lines are; folded lines are not. Its words are the runs of letters, digits and underscores in all of its
lines, at most 400. At most 64 blocks are reported, about a second after the screen stops moving, and nothing is while
the window is in the background or what is in front is not a file on disk (a new file, output, settings, a diff).
Changes go at most every two seconds, and the set on screen is said again with each "I am here" report, since
`parallaxd` forgets it over a pause.

`parallaxd` keeps no path: it writes a scrambled code for each block, with the number of words, to the log, which is
uploaded with the rest of the log. [Reading files and docs pages](../../docs/screen-reading.md) says what counts.

A block holding a line that changed while the editor was open is not reported until the window is reloaded, whoever
changed it: an agent, a formatter, a paste, and also your own typing, which already counts as input. A file written
while it was not open is left out whole. Limits: changes from before the plugin started, and files outside the
workspace written while not open, are not known. The editor cannot tell a scroll you made from one a program made.

## With the WakaTime plugin too

Nothing is counted twice: Parallax counts seconds, not heartbeats. While this plugin reports a project, `parallaxd`
keeps a WakaTime plugin's heartbeats for it as "you were here", but not as proof that you edited. What goes on to
Hackatime is not changed. In the few seconds before this plugin first reports, the WakaTime plugin is taken as before.

## Build and try

```sh
npm install
npm test          # builds, then tests without VS Code
npm run package   # a .vsix for "Extensions: Install from VSIX..."
```

To try it without touching the running tracker, serve the real API on another port with an empty data folder, then start
the editor with both set:

```sh
PARALLAX_TRY_DIR=<empty folder> PARALLAX_TRY_PORT=24877 cargo test -p parallax-agent serve_for_a_try -- --ignored
PARALLAX_DIR=<same folder> PARALLAX_API_PORT=24877 code --user-data-dir <tmp> --extensions-dir <tmp> --extensionDevelopmentPath <this folder> <a repo>
```

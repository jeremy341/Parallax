# Parallax for VS Code

For VS Code and editors built on it (VSCodium, Cursor, Windsurf). It tells the Parallax tracker **on this computer**:

- which workspace folder the focused window shows, while you are using it;
- that a file was saved, its path and language, how many of its lines you typed and how many changed any other way;
- that you looked through a diff (the source control view, a pull request, anything opened as one): for how long, and how
  many of its changed lines came on screen. It compares the two sides in memory and sends only those two numbers. This is
  kept as evidence and no rule counts it;
- that a task ran (test, build, lint or other), whether it passed, and how long it took. Not its name or command.
  Test results from the Test Explorer are not seen: VS Code does not yet give those to published extensions.

It looks at text only inside the editor: what a change inserted, to tell a keystroke from anything else, and the two
sides of a diff, to count changed lines. None of it is kept or sent. It sends nothing online and opens no port. It talks
to `parallaxd` on `127.0.0.1` with the same signed calls the `parallax` command uses. `parallaxd` keeps nothing from
excluded folders, or while paused or with tracking off.

## What counts as typed

A change is typed only when all of these hold: the window is focused and the file is the one in front; it is one key's
worth of text (a character, a bracket pair, Enter, Tab) at the cursor; and VS Code reports that the keyboard moved the
cursor. Backspace and Delete count when they take at most 8 characters beside the cursor, or exactly what you had
selected. Everything else is "not by hand": pastes, accepted completions and snippets, formatting, refactors, undo and
redo, agents, git, and anything changed outside the editor.

So some real work is missed: pasting, accepting completions, deleting a whole line or a word longer than 8 characters
with a shortcut, forward Delete, and input methods that insert several characters at once. A program that types single
characters at your cursor through VS Code's own typing command cannot be told from you.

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

# Token counts from tools Parallax has no reader for

Parallax reads token counts itself from Claude Code, Codex, OpenCode, Antigravity and Grok Build. For any other tool, its
plug-in, or your own script, can write the counts into a folder, and the tracker picks them up from there. The tracker
only reads those files. It never runs anything.

These counts are shown as **self-reported**: Parallax didn't read them from the tool and can't check them. They are token
statistics only. They are never counted as time and they are not evidence of anything: no review check, badge or program
reads them.

## Where to write

A folder named `token-plugins` in the tracker's data folder. Make it if it isn't there.

| System  | Folder |
|---------|--------|
| Windows | `%LOCALAPPDATA%\Parallax\token-plugins` |
| macOS   | `~/Library/Application Support/Parallax/token-plugins` |
| Linux   | `~/.local/share/parallax/token-plugins` (or under `$XDG_DATA_HOME`) |

If `PARALLAX_DIR` is set, it is `$PARALLAX_DIR/token-plugins`.

## The files

Files ending in `.jsonl`, directly in that folder, one JSON object a line, UTF-8, each line ending in a newline. Only
append: the tracker remembers how far it has read. A line with no newline yet is read once it has one.

| Field | | |
|---|---|---|
| `id` | required | Names this one reply, up to 128 characters. The same `tool` and `id` again count once, with the newest counts. |
| `time` | required | When, as RFC 3339: `2026-12-31T09:00:00Z`. |
| `tool` | required | Up to 32 of `a-z`, `0-9`, `-`, `_`, starting with a letter or digit. |
| `model` | required | The model's name, up to 100 characters. |
| `input` | | Input tokens not read from or written to a cache. |
| `output` | | Output tokens. |
| `cache_read` | | Tokens read from a cache. |
| `cache_write` | | Tokens written to a cache. |
| `reasoning` | | Reasoning tokens **not** already in `output`. Parallax adds them to output. |
| `project` | | The folder the work was in, as an absolute path on this computer. |

Counts are whole numbers from 0 to 1,000,000,000. A missing count is 0, and a line with every count 0 is left out.

Nothing else is read. Don't write prompts, replies, titles or file names: the tracker ignores any other field, and they
would only sit in your file.

`tool` can't be the name of a tool Parallax reads itself (`claude`, `claude-code`, `codex`, `opencode`, `antigravity`,
`grok`, `grok-build`, however they are punctuated).

## An example

```jsonl
{"id":"session-42/reply-1","time":"2026-12-31T09:00:00Z","tool":"my-agent","model":"example-model-1","input":1200,"output":450,"cache_read":8000,"cache_write":300,"project":"/home/sam/work/site"}
{"id":"session-42/reply-2","time":"2026-12-31T09:02:10Z","tool":"my-agent","model":"example-model-1","input":900,"output":200,"reasoning":50}
```

## What is left out

- A line that breaks a rule above, with a date over an hour ahead, or longer than 4,096 bytes. The rest of the file is
  still read.
- Links, sub-folders, files over 16 MiB (start a new file, for example each month), and more than 32 files (the first 32
  by name are read).
- Counts older than 30 days.
- Past 200,000 replies, 64 pairs of `tool` and `model`, or 100 project folders, anything new, until the tracker is
  restarted. Keep `model` to the model's name: what changes on every line uses up the pairs.
- A line whose `project` is in an [excluded folder](../README.md), or is not a path on this computer (a network share, a
  relative path). **A line with no `project` can't be matched to an excluded folder**, so say where the work was.
- Everything, unless **token stats** are turned on in your Parallax settings, and anything from while tracking was off.
  As with the tools Parallax reads itself, a timed pause does not leave token counts out.

A project folder is only used to work out the project's name. The path is not uploaded.

The tracker sends these counts only to a server that marks them self-reported. An older self-hosted server gets them
once it is updated.

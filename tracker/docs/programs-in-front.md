# Which programs were in front

The desktop app can show, inside a day, which programs were in front each hour: "14:00: VS Code 34 min, Chrome 12 min".
It is **off until the person turns it on** (desktop app, Settings, Privacy, or `parallax programs on`), and it **stays on
their computer**.

## What is kept

Per local day and hour: the program's name, the project its window showed where that is known, and the seconds it was in
front while the person was there.

- The name comes from the name of the program's process. No window title, address or document name is kept.
- "There" means what it means elsewhere in the tracker: the computer is not idle, which it reports after about a minute
  without input, so up to that minute is included. Nothing is counted asleep, while paused, with tracking off, or for an
  excluded folder's window. Excluding a folder does not remove what was kept before.
- It is its own total. **It changes no counted time.**

## Where it is

One file, `programs.json`, in the tracker's data folder, readable by the person's account only. It is not part of the
event log, so it is not uploaded, not in an export from the account, and `parallax analyze` does not read it.

Kept for 90 days, then deleted. "Delete what was kept" in the app, or `parallax programs delete`, deletes it at once.
`parallax uninstall --purge` removes it with the rest of the data folder; a plain `uninstall` leaves your tracked data,
this file included.

## Local API

For the desktop app and the command, signed with this run's secret like pause, and refused to any request with an
`Origin` (a browser extension or a web page): `GET /v1/programs?date=YYYY-MM-DD`, `POST /v1/programs/setting`
`{"enabled": true}` and `POST /v1/programs/delete`.

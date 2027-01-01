# Parallax desktop app: contract

The seams between the Rust side (`src-tauri/`) and the frontend (`src/`). Looks are in [DESIGN.md](DESIGN.md).

## Ground rules

- The app is a shell around the existing daemon. It does not change the counting rules, the daemon, the server or the database.
- Stack: Tauri 2 + SvelteKit (Svelte 5 runes, `adapter-static`, SPA mode, Vite, TypeScript strict).
- No AI models or inference. Counted time and agent time are never added.
- Every state that can fail (daemon missing, not signed in, token rejected, server unreachable, update required, tracking
  error) has a visible, worded state. No numbers that are not real outside clearly labelled sample data.
- The screen recorder is a replay buffer. It is off until the user picks a screen or window and presses Start. What it
  captures stays on this computer unless the user sends pictures for a check and never changes counted time. It works on
  Windows; [other systems](#recording-outside-windows) differ. See [Screen recorder](#screen-recorder) and
  [Checks](#checks).
- Navigation, in order: Today, Week, Day, Projects, Trends, Languages & Tools, Habits, Prompts, Search, Focus, Snapshots, Computers,
  Settings, Recording.

Dev: `npm run dev` (Vite on fixed port 1420) or `npm run tauri dev`. Build: `npm run build`, output in `build/`.

## Application windows

| label | url | purpose | size |
|---|---|---|---|
| `tray` | `/tray` | small status window next to the tray icon, created at its first click (`create: false`), no decorations, always on top, hidden on blur | 360×460, fixed |
| `main` | `/` | full window, created on demand (`create: false`), custom titlebar (no OS decorations), centered | 1280×820, min 760×480, kept inside the screen |
| `indicator` | `/indicator` | says that the replay buffer is on, with Pause and Off, and answers a save made with the shortcut. Always on top, on every virtual desktop, takes no focus, left out of captures (`contentProtected`), created when capture is turned on | 380×56, fixed |

- Closing `main` (X) **hides to tray**; the app keeps running; the daemon keeps running on its own regardless.
- A hidden or minimized `main` or `tray` has its webview hidden too, so its page stops drawing and its timers slow down.
  One that stayed hidden (not merely minimized) for 5 minutes is closed, and built again when asked for. `main` comes
  back on the same address, at the same place and size; what only the page held (scroll position, open dialogs, unsent
  form input) starts over. With no webview left, the WebView2 processes end; the tray icon, the tracker poller and the
  recorder carry on. See `src-tauri/src/webviews.rs`.
- Tray icon click: toggle `tray` window. Tray menu: a status line, Open Parallax, Pause tracking (30 min / 1 h / until
  tomorrow), Resume tracking, Turn tracking off / on, a recording line with Save the last minutes, Pause, Resume and
  Turn recording off, Quit. Capture cannot be turned on from the tray. The icon has a red dot while capture is on, an
  amber one while paused or after it ended by itself. A tracker command that fails opens the tray window with the reason.
- Single instance. A second launch focuses `main`.
- Titlebar is drawn by the frontend (`data-tauri-drag-region`); backend grants the window permissions and exposes
  `window_minimize`, `window_toggle_maximize`, `window_close_to_tray` commands.

## The app's own update

`updates.rs`, main window only: `update_status()`, `update_check()` and `update_install()`. The first two answer
`{ state, version }`, where `state` is `off`, `unknown`, `checking`, `current`, `downloading`, `ready` or `failed`.
Changes are also sent as the `app://update` event. `update_install` restarts the app, and refuses while the recorder
holds pictures. Unasked, an update installs only while neither the main nor the tray window is shown, and the app then
starts again without a window.

## IPC (backend implements, frontend calls through `src/lib/ipc.ts`)

All commands return `Result<T, String>` (frontend sees a rejected promise with a plain, user-readable message).
Field names are `snake_case` on the wire.

Each window may call only what it uses: `build.rs` names every command, and `capabilities/` gives them out (`default.json` to all
three windows, `tray.json`, `main.json`). The indicator can only read status and pause, resume, stop or dismiss the
recording; recordings can be read and changed from the main window only. A new command goes in `generate_handler!`, in
`build.rs` and in one of those files; `tests/security.test.mjs` checks that. The built pages run under the Content
Security Policy in `tauri.conf.json`: nothing is loaded from anywhere but the app itself.

```ts
type DaemonStatus = {
  reachable: boolean;            // false = daemon not running / local API unreachable
  installed: boolean;            // parallaxd found in the install folder
  version: string | null;
  local_only: boolean;
  focus: string | null;          // what the daemon currently sees in focus
  idle: string | null;
  today_secs: number;            // this device only
  paused_until: number | null;   // unix seconds
  tracking_off: boolean;
  tracking_error: boolean;
  window_kinds: boolean | null;   // null: a tracker without the setting
  programs: boolean | null;       // the programs in front are kept on this computer; null: a tracker that can't
  save_error: string | null;     // why the daemon cannot write its log, while it cannot
  username: string | null;
  server: string | null;
  last_upload: number | null;    // unix seconds
  upload_error: string | null;
  token_rejected: boolean;
  update: string | null;
  update_required: boolean;
  update_min_version: string | null;
  update_latest_version: string | null;
  signin: unknown;               // pass through the daemon's `signin` value untouched
  problem?: string | null;       // the tracker answered in a way the app cannot read; not the same as not running
};
type AppInfo = { app_version: string; os: 'windows'|'macos'|'linux'; arch: string; autostart: boolean; install_dir: string | null };

daemon_status(): DaemonStatus                       // never rejects when the daemon is merely down: returns reachable:false
daemon_pause(duration: 'half_hour'|'hour'|'tomorrow'): DaemonStatus
daemon_resume(): DaemonStatus
daemon_set_tracking(on: boolean): DaemonStatus
daemon_set_window_kinds(on: boolean): DaemonStatus
daemon_set_programs(on: boolean): DaemonStatus
daemon_delete_programs(): DaemonStatus
daemon_programs(date?: string): ProgramDay    // main only; today without a date. tracker/docs/programs-in-front.md
                                              // ProgramDay = { on, date, any, rows: { hour, program, project, seconds }[] }
daemon_start(): DaemonStatus                  // start through the installed service (systemd, launchd), otherwise detached
                                              // from the app; rejects if the tracker does not answer in time
app_info(): AppInfo
set_autostart(on: boolean): AppInfo
notice_get(): boolean                              // the Settings switch "Tell me when pictures are asked for", on at first
notice_set(on: boolean): boolean
open_main_window(page?: string): void               // show/create `main`, emit `app://navigate` with the page
hide_tray_window(): void
open_external(url: string): void                    // https only, allow-list in Rust
window_minimize(): void
window_toggle_maximize(): void
window_close_to_tray(): void
take_action_error(): { title, message } | null      // tray only: the failure that happened before the page listened
quit_app(): void                                    // quits the app, NOT the daemon; ends capture and deletes the buffer
local_report(): LocalReport                         // main only: this computer's report, src/lib/data/local.ts

// Screen recorder. The types are in src/lib/recording/types.ts.
recording_status(): RecordingStatus
recording_sources(): RecordingSource[]              // screens and windows to pick from; rejects where nothing can be recorded
recording_start(source: string): RecordingStatus    // the only way capture is turned on
recording_pause(): RecordingStatus
recording_resume(): RecordingStatus
recording_stop(): RecordingStatus                   // takes one last picture unless paused, then turns capture off; the
                                                    // buffer can be saved until it is too old
recording_dismiss(): RecordingStatus                // the user has read why capture ended by itself
recording_save(): RecordingStatus                   // the last `save_min` minutes; rejects when there is nothing to save
recording_hold(on: boolean): RecordingStatus        // keeps everything from now on, or stops doing that
recording_discard(): RecordingStatus                // deletes what is in the buffer and not kept
recording_set_settings(settings: RecorderSettings): RecordingStatus
recording_list(): Recording[]                       // what is kept; read again when `kept_rev` changes
recording_open(id: string): Playback                // frames and what is covered, read from the log
recording_frame(id: string, n: number): ArrayBuffer // one PNG or JPEG, decrypted in memory
recording_set_forever(id: string, on: boolean): RecordingStatus
recording_delete(id: string): RecordingStatus       // with its footage, except what something else kept shares
recording_edits(id: string): Edited                 // cuts and covered areas, and what a reviewer would get
recording_edit(id: string, change: Change): Edited  // cut, uncut, cover or uncover
recording_erase_cut(id: string): Edited             // deletes the cut pictures for good, wherever they are kept
recording_review_frame(id: string, atMs: number): ArrayBuffer // one PNG or JPEG as a reviewer would get it; rejects for anything cut

// Checks. The types are in src/lib/proof/types.ts.
proof_list(): Checks                                // whether checks are on, and this computer's requests
proof_set(on: boolean): Checks
proof_prepare(id: number): Prepared                 // which recorded pictures cover an open request
proof_picture(id: number, atMs: number): ArrayBuffer // one of them, exactly as it would be sent
proof_send(id: number, version: string): Sending    // `version` from proof_prepare; refused if the pictures changed since
proof_withdraw(id: number): Checks                  // takes sent pictures back, until a reviewer has answered
```

Events (backend → frontend, `listen()` from `@tauri-apps/api/event`):

- `daemon://status` payload `DaemonStatus`. The backend polls every 2 s while a window is visible and every 15 s while
  none is, also with every window closed. Consecutive failures back off up to 60 s. Visible polling emits every result; hidden polling emits only when
  status changes. Commands that change state emit a status after succeeding.
- `app://navigate` payload `{ page: string }` (e.g. `"settings"`).
- `app://action-error` payload `{ title: string, message: string }`: a tray menu command failed. If the tray window did
  not exist yet, its page fetches the same value with `take_action_error` once it listens.
- `recording://status` payload `RecordingStatus`, after every picture and every change. `rev` grows; drop a lower one.
- `proof://sending` payload `Sending`: how far a send has come, and why it stopped.

Daemon bridge rules: the daemon's local API is loopback. The content of `local-api.secret` in the daemon's data dir (new on
every daemon start) is never sent: the daemon first proves it knows it, then each call is signed and each reply signed back
(`tracker/crates/core/src/local_auth.rs`). A daemon from before this answers the challenge with 404 and is reported as older.
The API port and data directory are defined in
`tracker/crates/core/src/paths.rs`; the daemon creates and checks the secret in `tracker/crates/agent/src/api.rs`; the
desktop bridge reads it in `apps/desktop/src-tauri/src/bridge/client.rs`. The secret never goes to the frontend or logs.
Sign-in: the frontend reads the daemon's `signin` value and displays an idle, waiting-code, failed or unknown state. The
app currently has no command or URL from the daemon to start sign-in. The welcome page's "Connect in browser" and
"Pair a device" buttons are disabled; the Settings link routes to the app's local `/welcome?reauth=1` page and does not
start authentication. Do **not** imply that `open_external` can begin sign-in or invent a daemon endpoint.

## Screen recorder

Rust: `src-tauri/src/recorder/`. `replay.rs` has the rules of the buffer, `kept.rs` what stays, `footage.rs` the files and
what they cover, `writer.rs` the one thread that writes and deletes them, `edit*.rs` cuts and covered areas, `old.rs` recordings from before the buffer, `seal.rs` the encryption,
`identity.rs` the names for where footage is from, `signals.rs` the tracker's log, `private.rs` what is never captured,
`settings.rs` the choices, `windows.rs`, `linux.rs` and `macos.rs` the pictures, `encode.rs` their files, and `mod.rs`
the commands and threads. Everything but the system files and `mod.rs` runs in tests with a made-up clock.
`RecordingStatus` says which system it is (`system`), why nothing (`unavailable`) or no whole screen (`screens_off`)
can be recorded, and why what is on the disk cannot be opened (`sealed_away`). The rest of this section describes
Windows where it names it.

Capture:

- One picture every 10 s of the picked screen or window, longest side at most 1920 px. It is kept as PNG or as JPEG
  (quality 80, colour of every pixel), whichever file is smaller: as a rule PNG for text and windows, JPEG for
  photographs. A PNG of a picture at its own size is exact; in one that was scaled down every colour part is rounded to
  steps of 8. Recordings from before hold JPEG only, and both are played, cut and covered. The frame rate is one
  setting, `FRAME_INTERVAL_MS` in `footage.rs`; it does not compile faster than one picture a second, the most the
  capture plan allows for. The pages read it from `interval_ms`. For 10 s after capture
  is turned on, after a resume and when a session begins it is one every 2 s, so a few seconds of work show up. There is
  also one at once when the user saves, turns capture off or stops keeping everything, and when something else is on the
  screen: another window came to the front, a captured window came back, the computer was unlocked. That is looked for
  once a second. Such a picture is put off until 2 s after the last one, never left out. It is a timelapse, not video. No sound, no camera, no network, no video encoder. The mouse pointer is not drawn.
- The indicator has loaded and is on the screen before the first picture is taken; if it cannot be shown, nothing is
  captured. Pause takes effect at once: a picture that was being taken at that moment is thrown away. Turning off first
  waits up to 2.5 s for its last picture. While paused there is none, so pausing first ends capture without one.
- A picture is taken on a thread of its own. Drawing a window waits for the program that owns it, so a window that does
  not answer within 2 s is not asked to draw (`not_responding`). The pixels have to be read within 3 s of the moment the
  picture was asked for, and the whole of it is waited for 5 s; otherwise it is dropped and its time is a gap
  (`stalled`). While such a picture is still held up no other one is started, so there is never more than one.
- A screen is known by its device, not its number. A picture is dropped when screens are rearranged while it is taken.
  A window is drawn by itself: other windows on top of it are not in the picture, and it is captured while covered.
- A window that refuses capture is not captured when picked itself. In a capture of a whole screen it is black or
  missing. That is not a gap, but the picture says so (`withheld`).
- Never captured: the apps in `exclude_apps` (at first password managers and the password prompt of Windows) and browser
  windows that say that they are private: Edge and others by their title, Firefox and what is built on it by the app id of
  the window, in any language, or by their title. A screen is not captured at all while one of them has a window on it that
  is not minimized, also behind others, because what shines through cannot be told. It is looked for before the picture,
  0.3 s later when closing windows have faded out, and once more after it. The gap is called `private`; the app's name is
  shown while it lasts and not written down. A window without a program that Windows can name counts as excluded. An
  excluded window cannot be picked. A changed list applies at once, also to a picture being taken.
- Also never in a capture of a screen, whatever is excluded: Windows notifications and the previews of the taskbar and of
  Alt+Tab, which can show what those windows show. `EnumWindows` leaves them out, so they are looked up by window class
  (`SHELL_SURFACES` in `windows.rs`). The gap is called `private` too.
- Limits of that, which the page states: **Chrome and Brave do not say** that a window is private, neither in the title
  nor in any other property of the window (tried in December 2026), so they have to be excluded as a whole; Opera, Vivaldi
  and Arc are not known to. A Firefox that is always private is known by its title alone. A website is not an app.
  Notifications and previews are known by the window classes of Windows 11 (a notification was looked for on build 26300 in
  December 2026; the preview classes were not tried), so a change of Windows can let them through. The taskbar itself is
  captured. A window that opens and closes again within the milliseconds of a picture is missed.
- Windows has no permission for this kind of capture that a user could take away. What comes closest is handled as a gap:
  a locked or disconnected session, a security prompt, a window that refuses capture, a screen that is gone.
- While the computer is locked or asleep there is nothing to capture. It goes on afterwards, however long that took; the
  first recorder paused after ten minutes without a picture, which would have ended project sessions. Closing the captured window
  ends capture. After a start of the app, capture is always off.

### Recording outside Windows

The rules of the buffer, the files, cuts, covers and sending are the same code. What differs:

**Linux on X11** (`linux.rs`). Type-checked, **never run against an X server**, and not startable unless the app is built
with the cargo feature `untried-recorder`. The checks to pass first are in `tests/linux-recorder`.

- Offered only in an X11 session (not with `WAYLAND_DISPLAY` set, `XDG_SESSION_TYPE=wayland` or the `XWAYLAND`
  extension), with Composite, RandR 1.5 and X-Resource, a compositing manager, and logind (or elogind).
- Whole screens only when the compositor is picom, compton or xcompmgr. Others draw notifications and previews that are
  no windows, so with them only single windows are offered.
- A screen: all shown windows of the root and everything inside them are looked at, with the X server held, before and
  after a wait of 500 ms in which nothing may open, close or move, and the picture is read while it is still held.
  Then the server is let go and they are looked at once more. The same after reading a window.
- A window: read from the pixmap the compositor keeps for it, so what covers it is not in it. A private window lying
  over it stops the picture too, because a window that grows gets what is on the screen there until it draws. A window
  that knows `_NET_WM_PING` and does not answer is not read. A window whose process the server cannot tell is not
  offered.
- A program is known by the file name of its process (X-Resource says which) and by `WM_CLASS`, with the names Linux
  packages give browsers. A window with neither is never in a picture. So is a notification window.
- Locked: logind says the session is inactive or locked, a screen saver on the session bus says it is on, or another
  program holds the keyboard. Also when logind or the session bus cannot be asked, or a screen saver that runs fails to
  answer (one that says it does not support the question is passed over).
- Sealed with XChaCha20-Poly1305 (`aead.rs`), a new random nonce each time and the same context as with DPAPI as
  associated data. The key is in the Secret Service (`secret_service.rs`); it is made only when the user presses Start.
  No key store, a locked keyring or a GNOME keyring without a password: no recording. What is on the disk is read back
  only once the key is there, so a locked keyring deletes nothing. It is read back also where nothing can be recorded
  right now, as in a Wayland session.
- Limits: the indicator is in pictures of a screen (`contentProtected` does nothing here); a program that draws nothing
  where its window grew keeps what was on the screen there, a private window too, and pictures of it then show that; whether another key store than GNOME's protects its key
  with a password cannot be told.

**Linux on Wayland** is not offered: an app cannot see which windows are on a shared screen.

**macOS** (`macos.rs`, `keychain.rs`). Written and type-checked, **never run on a Mac**, and not startable unless the
app is built with the cargo feature `untried-recorder`. It is for macOS 14 and newer and uses
`SCScreenshotManager`. A picture of a screen is composited from exactly the windows that were looked at; the Dock,
notifications and menu bar icons are left out. The key is in the login keychain. Whether the screen is locked is read
from a key of the session dictionary that Apple does not document.

The buffer:

- Footage is written in segments of a minute: a log and its pictures. A segment that ended longer ago than the buffer is
  long (5, 15, 30 or 60 min, default 15) is deleted, whether capture is on, paused or off. So the buffer never holds more
  than its length and one segment, and turning capture off leaves the rest savable until it is too old.
- Saving while capture is off gives what is still in the buffer, and says that capture was off when there is nothing. The
  shortcut does nothing then, because it is not registered.
- Saving first takes a picture of that moment, then keeps the segments of the last minutes. Whole segments are kept, so a
  clip can begin up to a minute earlier than asked. Nothing from before capture was turned on is in it.
- The shortcut (default `Ctrl+Alt+F10`) is registered only while capture is on. If another program has it, the page says so.

What stays (`recordings/kept/<id>.json` names the segments; no footage is copied):

- Clips and "keep everything from now on" stay until the user deletes them.
- Sessions: with `keep_sessions` on, every event of project work in the tracker's local log (`events-*.jsonl`, read
  only) keeps the footage from 10 min before it to 10 min after it, the same reach the counting rule has around an
  event. Signs that follow each other extend one session, so its start stays however long it gets. Events while the
  tracker says nobody is there do not count. Sessions are deleted 7 days and 30 minutes after they end, unless the user keeps them,
  so that one is still there when a request for its minutes falls due.
  On the last day the page and, while capture is off, the tray menu say so (`expiring`). There is no notification.
  Without the tracker no session is recognized, and the page says so.

What is known about every picture, for checking a claim against it later:

- In its log entry: `t`, milliseconds since the run began on the running clock of the computer, sleep included; `n`; size;
  bytes of the sealed file; and `shot`: `wall_ms` (what the clock of the computer said), `took_ms` (the pixels were read
  between `t` and that long after it), `why` (`interval`, `start`, `resume`, `session`, `context`, `save`, `end`), `digest`
  (`sha256:` of the picture file before it was sealed), `visible` (percent of a captured window that other windows left visible)
  and `withheld`. Opening a picture checks the digest.
- In the first entry of every segment: when the run began, the surface, `origin` (device, boot and surface id, the running
  clock at the beginning, the interval that was asked for) and `clock` (revision and time of day). When the clock of the
  computer is set by a second or more, a new segment with the next revision begins.
- The ids are random or salted hashes. The salt is sealed in `recordings\identity`. Windows has no documented boot id, so
  `boot_id` is new at every start of the app. A window has another `surface_id` after that, a screen keeps its own.
- `recording_open` adds these to `frames`, and `source` (ids and clock mappings) and `health` (paused, missing and edge
  time, longest gap, slowest picture, covered and withheld pictures). All of it is missing for footage from before.
- **None of it proves anything to somebody else.** A program that runs as the user can write a log with matching digests.

Cuts and covered areas (`recordings/edits/<run>.bin`, encrypted like the logs):

- They belong to the footage, not to one kept recording. A clip and a session that share a minute share its cuts too.
- Times are Unix ms of the moment on the screen, half-open. The names follow `tracker/docs/submission-contract-v2.md`.
- Covered time lies between two pictures that follow each other. A cut therefore reaches from the last picture that stays
  before it to the first one after it, and overlapping cuts count once. A picture never stands in for a removed one.
- An area is painted over in the pixels, grown to whole blocks of 16, and the picture is made anew in the same format. It takes no time away. A
  picture of another size than the one it was drawn on, or with nothing left to see, is left out like a cut one.
- The preview is made from `Edited.review` and `recording_review_frame` alone: pictures by time, covered time, cuts, areas
  and gaps. It has no window title, app, project, file name or picture number, and no reason for a gap inside a cut.
- A cut can be undone until its pictures are deleted for good. The user's own pictures are never painted over, so what is
  under an area stays on this computer until that time is cut and deleted, or the recording is.
- When the edits cannot be read there is no preview at all.
- Covered time is not counted time. A preview is sent nowhere, except as the pictures for a check (below). Digests,
  packets and submitting are not built.

## Picture checks

Rust: `src-tauri/src/recorder/proof.rs`. The server's side is in `tracker/docs/proof.md`.

- The app does not talk to the server. The daemon passes the calls on with the device token, at these signed local
  endpoints (`tracker/crates/agent/src/api_proof.rs`): `GET /v1/proof`, `POST /v1/proof` `{ "on" }`,
  `POST /v1/proof/{id}/pictures/{at_ms}` (one JPEG, at most 4 MiB), `POST /v1/proof/{id}/send` (the app sends
  `{ "terms": 1 }`, passed on as sent) and
  `POST /v1/proof/{id}/withdraw`. It answers `signed_out` without an account and `unsupported` for a server without
  checks, which hides the section.
- The page names a request and nothing else: no pictures, paths or times. Rust reads the request again, takes the
  pictures of its minutes from kept recordings (not from the loose buffer) with the same code as the preview, so cut time
  is left out and covered areas are painted over, and encodes each as JPEG.
- A send that stopped goes on where it was while the app runs. After a restart it begins again. A cut or a cover, and
  "Do not send", take back what an unfinished send put on the server.
- The page asks for requests every 15 minutes while the main window's page is loaded, and on opening Recording.
- `src-tauri/src/notice.rs` asks every 15 minutes too, from the status poller, so also with every window closed (a
  minute after a look that failed), unless its switch is off. While checks are on, open requests it has not told about
  make one Windows notification: the minutes asked for and the day to answer by, or for several their number. A click
  opens the Recording page at the checks. The told ids and the switch are in `notices.json` in the app's local data
  folder. Windows' own settings decide whether it shows. It needs the Start menu entry the installer makes, which
  carries the app's id, so a build that was not installed shows nothing. A click is heard while the app runs. Nothing
  is shown on other systems.

Files, in `%LOCALAPPDATA%\app.parallax.desktop\recordings\` (elsewhere in `recordings` in the app's local data folder):

- The buffer and what is kept may use 4 GB together. When that is full the oldest of the buffer goes first, then capture
  ends and says why. Nothing kept is deleted to make room.
- Pictures, logs and project names are encrypted with Windows DPAPI for the user's account. Windows holds the keys, and
  each entry is bound to its place, so moving or changing files does not go unnoticed. This keeps out other accounts and
  whoever has only the disk. It does **not** keep out programs the user runs themselves. Which segments a kept thing
  has and when it was made is readable, so that it can still expire and be deleted when the keys are gone.
- Recordings of the first recorder, plain folders in `recordings\`, are encrypted and listed as kept at the next start of
  the app, and the plain files are deleted once that worked.
- One thread writes and deletes the files, in the order things happened. Capture, Pause and Off do not wait for the
  disk, and nothing queued earlier comes after a deletion or a cut. At most 8 pictures wait to be written. One taken
  while they do is not written, and its time is a gap (`lost`). Everything else in the queue is small and always taken.
- A picture counts as captured once it is on the disk: until then the status, the list, playback and a review leave it
  out. Cuts and deletions reach it all the same.
- A picture is written before the log line that names it, and forced to the disk right after. After a crash everything
  that got there can be read, nothing that was still waiting is claimed, the recording is marked as cut off, and what is
  still young enough can be saved. A power cut can leave the newest pictures empty; they are looked for at the next start
  and count as lost.
- If the disk refuses a picture, a log or what is kept, capture ends and says so; a picture that did not arrive is a gap.
  Replacing and deleting that failed is tried again every two seconds while the app runs. A cut whose pictures stayed
  behind deletes them at the next start.
- Saving, keeping, deleting, cutting and the settings answer once their files are done, which can take as long as the
  disk does, and reject when that failed, although the change already applies while the app runs.
- Quitting the app deletes the buffer and waits at most 5 s for the disk. What the disk has not done by then has not
  happened: footage that stayed is like any other at the next start, and a recording deleted just before can be back.
- Dates are kept by the app: what is due while it is not running goes at its next start. Deleting removes the files; an
  SSD or a backup may still hold their encrypted bytes.
- Captured time comes from the log alone. Two pictures cover the time between them only when they are close enough
  together; everything else is a gap with its reason: asleep, locked, window hidden, capture refused by the window,
  something excluded on the screen, window not responding, screen disconnected, blank picture, picture failed, late or lost since. A gap is never filled in.

Where the idea comes from: Hack Club's [Lapse](https://github.com/hackclub/lapse) (MIT, read at `2b4b57f`) and the
[Lookout](https://github.com/hackclub/lookout) recorder it uses (AGPL-3.0, read at `b4e3b7d`). The 10 s between pictures
and a minute played in a second follow Lookout. No code was copied from either.

## Extras on this computer

What the app keeps beside the tracker's report. None of it is sent anywhere, none of it changes counted time, and each
thing that does something on its own is off until it is set. The choices are in `prefs.json` in the app's local data
folder (`prefs.rs`). All these commands are the main window's; the types are in `src/lib/extras/types.ts`.

### Snapshots (`snapshots.rs`, `recorder/snapshot.rs`, `repo.rs`)

A picture of a screen or window with the project, git branch, newest commit (short id and subject) and a note. The
picture is taken by the recorder's code and rules, so an excluded app, a private browser window or a locked screen means
no picture. It is held in memory and shown; only Keep writes it, as a PNG or JPEG and a JSON file in `snapshots` in the
app's local data folder. These are ordinary files, not encrypted like recordings. The project is the one of the newest
sign of work in the tracker's log in the last half hour; its folder comes from the tracker's `project-ids.json`, skipping
excluded folders. A global shortcut (off until picked) takes the window in front or the main screen. While a picture of a
screen is taken from the page, the main window is minimized.

```ts
snapshot_take(source: string): Snapshot       // a source id from recording_sources; not kept yet
snapshot_pending(): Snapshot | null
snapshot_pending_picture(): ArrayBuffer
snapshot_keep(note: string): Snapshot
snapshot_discard(): void
snapshot_list(): Snapshot[]                   // newest first
snapshot_picture(id: string): ArrayBuffer
snapshot_delete(id: string): void
snapshot_save_copy(id: string): string        // copies into Downloads, returns the path
snapshot_open_folder(): void
snapshot_settings(): SnapshotSettings
snapshot_set_settings(shortcut: string | null, takes: 'front' | 'screen', introSeen: boolean): SnapshotSettings
```

Event `snapshot://pending`: the shortcut took a picture that waits to be kept.

### Focus timer (`timer.rs`, `focus_hint.rs`)

A countdown, Pomodoro rounds (lengths can be set) or counting up. It runs in the app, so it goes on with every window
closed and ends when the app quits. A focus block that ends starts a break by itself; the next focus block waits. Phase
ends are Windows notifications. Focus time and finished blocks per day are in `timer.json`. It changes nothing in counted
time and blocks nothing. A gap of two minutes between ticks (the computer slept) pauses it. The hint is off at first; it
reads the `window_kind` events of the tracker's log and says once per focus block when a game, video or social window has
been in front for two minutes, only while the tracker notes window kinds.

```ts
timer_state(): TimerState
timer_start(mode: 'countdown' | 'pomodoro' | 'up'): TimerState
timer_pause(): TimerState
timer_resume(): TimerState
timer_stop(): TimerState
timer_skip(): TimerState                       // from a break to the next focus block
timer_set_lengths(lengths: TimerLengths): TimerState
```

Event `timer://state` with a `TimerState` after changes that were not a page's own call.

### Alerts (`alerts.rs`)

Four Windows notifications, each off until turned on in Settings, App: a daily target in counted minutes, a break
reminder after N minutes of work without a 5 minute break, the day's counted time at a chosen hour, and a word when the
tracker has stopped or is turned off while the computer is in use (5 minutes; not for a timed pause). They run on a
thread of their own, looking every half minute while any is on. Work is counted time that grows while there was input
in the last 5 minutes. Each is told once per event; `alerts.json` remembers the day's and the stopped one over a
restart. Turning one on does not tell what is already past.

```ts
alerts_get(): AlertPrefs
alerts_set(alerts: AlertPrefs): AlertPrefs
```

### Floating window (`floating.rs`, `src/routes/float`)

A fourth window, `float`, off until turned on in Settings, App: today's counted time, the daily target while that alert
is on, and the focus timer's buttons. It stays on top, starts in the lower right corner, remembers where it was dragged
and its close button turns it off. Screen captures leave it out. It has its own capability (`capabilities/float.json`):
it can read today and steer the focus timer, nothing else.

```ts
float_get(): boolean
float_set(on: boolean): boolean
```

### Pause shortcut (`shortcuts.rs`)

A global shortcut, off until picked in Settings, App, that pauses tracking for 30 minutes, an hour or until tomorrow, and
resumes it when it is paused. A Windows notification says what happened, or why nothing changed.

```ts
pause_shortcut_get(): PauseShortcut
pause_shortcut_set(shortcut: string | null, duration: 'half_hour' | 'hour' | 'tomorrow'): PauseShortcut
```

### Week (`src/routes/(app)/week`, `src/lib/data/week.ts`)

This week, or an earlier one within the report's 90 days, beside the one before: counted time, days worked, best day,
top project, days in a row, the split by activity, the days and, while that alert is on, how often the daily target was
reached. It only adds up `local_report`. The running week is compared over the same number of days.

### Day and notes (`src/routes/(app)/day`, `src/lib/data/day.ts`, `notes.rs`)

One day of the report's 90 in order: stretches with project and kind (the same work less than a minute apart is one),
with notes and snapshots at their times. Notes are those of `parallax note`, read from the tracker's `notes.jsonl`. The
app adds one (to today, with or without a project whose folder is known) and deletes one by running that command, so the
tracker stays the only writer. A note counts no time.

```ts
notes_list(): Notes                                   // { notes, projects }
note_add(text: string, project: string | null): Notes
note_delete(id: number): Notes
```

### Search (`search.rs`, `src/routes/(app)/search`)

Over every day with a log on this computer, not only the report's 90: projects, apps and editors, the commits made here
(with their subjects, asked of git in the known folders), notes and snapshots, filtered by project and dates. A day's log
is read once and held until the file changes. It sends the newest 200 results and the count of all of them.

```ts
search(query: SearchQuery): SearchFound
```

### Time-lapse (`recorder/timelapse.rs`, Windows)

In a kept recording's player: an MP4 (H.264, 15 pictures a second) of what a reviewer would get, 15 to 120 times
faster, encoded by Windows' Media Foundation. Cut time takes none of it and covered areas are painted over. It is kept in
`timelapses` in the app's local data folder as an ordinary file, not encrypted, and deleted with its recording or when an
edit changes what the recording shows.

```ts
recording_timelapse_get(id): Timelapse | null
recording_timelapse_make(id, speed: 15 | 30 | 60 | 120): Timelapse
recording_timelapse_delete(id): void
recording_timelapse_open_folder(): void
```

## Data for the pages

The dashboard and project views are intended to use `/api/app/dashboard` and `/api/app/project`, whose types are mirrored
from `site/src/app/api.ts`. Prompts and Settings mirror `/api/app/prompts` and `/api/app/settings`, as described in
`src/lib/data/extra.ts`. None of these sources makes a request yet. How the app will authenticate to those routes is an
**open decision** (browser session vs. a token read path). Therefore:

- `src/lib/data/source.ts` exports a `DataSource` interface with three sources. In the app window the dashboard and
  project pages use `localSource` (below); in a plain browser `mockSource`, clearly labelled sample data. `httpSource`
  is a typed stub that throws "not connected yet", and will replace `localSource` once the app can sign in. Computers
  and the account parts of Settings use the sample source in `src/lib/data/extra.ts`; its HTTP source is also a stub.
- The live daemon bridge supplies device status. The tray window shows daemon `today_secs` as "this device"; it is not
  an account total.

### This computer's report

`local_report` (`src-tauri/src/local_report.rs`) runs the installed `parallax report --date D --json`, with and without
`--spans`, for each of the last 90 days that has a log, and reads the log for commits, prompt and word counts, and when
each agent app or editor last reported. It counts nothing itself, writes nothing and sends nothing. A day whose logs
and program have not changed is not asked about again while the app runs. `src/lib/data/local.ts` adds the spans up.

- Every page that shows these says "From this computer only, not your account", with the rule the tracker named.
- The tracker labels each span with the agent app or editor it was in and the language (`tracker/crates/core/src/label.rs`).
  A span is cut where the answer changes, so the labels add no time. An older tracker has no labels, and the Languages &
  Tools page says to update it.
- What the report does not say stays unsaid: agent runtime is per day only, not per project.
- A commit that was pulled or merged in (`via: "arrived"`) was not made here and is not listed or counted.
- A prompt in a session T3 Code ran is T3 Code's, by the same rule as the tracker's labels: T3 Code noted at least half
  of that session's replies.
- A streak follows the server: days with at least 15 minutes, back from today or else from yesterday.
- `?sample=local`, `local-empty` and `local-error` draw these screens in a browser from a made-up report.

## Checks

- Frontend: `npm run check` and `npm run build` in `apps/desktop`.
- Rust, from `apps/desktop/src-tauri`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
- Sending pictures for real, from `apps/desktop`: `node tests/e2e-proof.mjs` (Windows, a Postgres container, port 8791
  free). A made-up recording goes through this code, the tracker's local API on a data folder and port of its own
  (`tracker/crates/agent/src/proof_e2e.rs`, not all of parallaxd) and a local server with mock sign-in, into its picture
  folder. The request is put into the database by hand.

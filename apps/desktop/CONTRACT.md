# Parallax desktop app: contract

The seams between the Rust side (`src-tauri/`) and the frontend (`src/`). Looks are in [DESIGN.md](DESIGN.md).

## Ground rules

- The app is a shell around the existing daemon. It does not change the counting rules, the daemon, the server or the database.
- Stack: Tauri 2 + SvelteKit (Svelte 5 runes, `adapter-static`, SPA mode, Vite, TypeScript strict).
- No AI models or inference. Counted time and agent time are never added.
- Every state that can fail (daemon missing, not signed in, token rejected, server unreachable, update required, tracking
  error) has a visible, worded state. No numbers that are not real outside clearly labelled sample data.
- The screen recorder is a replay buffer. It is off until the user picks a screen or window and presses Start. What it
  captures stays on this computer, never changes counted time, and it works on Windows only. See
  [Screen recorder](#screen-recorder).
- Navigation, in order: Today, Projects, Trends, Languages & Tools, Habits, Prompts, Computers, Settings, Recording.

Dev: `npm run dev` (Vite on fixed port 1420) or `npm run tauri dev`. Build: `npm run build`, output in `build/`.

## Application windows

| label | url | purpose | size |
|---|---|---|---|
| `tray` | `/tray` | small status window next to the tray icon, no decorations, always on top, hidden on blur | 360×460, fixed |
| `main` | `/` | full window, created on demand (`create: false`), custom titlebar (no OS decorations), centered | 1280×820, min 760×520 |
| `indicator` | `/indicator` | says that the replay buffer is on, with Pause and Off, and answers a save made with the shortcut. Always on top, on every virtual desktop, takes no focus, left out of captures (`contentProtected`), created when capture is turned on | 380×56, fixed |

- Closing `main` (X) **hides to tray**; the app keeps running; the daemon keeps running on its own regardless.
- Tray icon click: toggle `tray` window. Tray menu: a status line, Open Parallax, Pause tracking (30 min / 1 h / until
  tomorrow), Resume tracking, Turn tracking off / on, a recording line with Save the last minutes, Pause, Resume and
  Turn recording off, Quit. Capture cannot be turned on from the tray. The icon has a red dot while capture is on, an
  amber one while paused or after it ended by itself. A tracker command that fails opens the tray window with the reason.
- Single instance. A second launch focuses `main`.
- Titlebar is drawn by the frontend (`data-tauri-drag-region`); backend grants the window permissions and exposes
  `window_minimize`, `window_toggle_maximize`, `window_close_to_tray` commands.

## IPC (backend implements, frontend calls through `src/lib/ipc.ts`)

All commands return `Result<T, String>` (frontend sees a rejected promise with a plain, user-readable message).
Field names are `snake_case` on the wire.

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
daemon_start(): DaemonStatus                  // start through the installed service (systemd, launchd), otherwise detached
                                              // from the app; rejects if the tracker does not answer in time
app_info(): AppInfo
set_autostart(on: boolean): AppInfo
open_main_window(page?: string): void               // show/create `main`, emit `app://navigate` with the page
hide_tray_window(): void
open_external(url: string): void                    // https only, allow-list in Rust
window_minimize(): void
window_toggle_maximize(): void
window_close_to_tray(): void
quit_app(): void                                    // quits the app, NOT the daemon; ends capture and deletes the buffer

// Screen recorder. The types are in src/lib/recording/types.ts.
recording_status(): RecordingStatus
recording_sources(): RecordingSource[]              // screens and windows to pick from; rejects outside Windows
recording_start(source: string): RecordingStatus    // the only way capture is turned on
recording_pause(): RecordingStatus
recording_resume(): RecordingStatus
recording_stop(): RecordingStatus                   // turns capture off; the buffer can be saved until it is too old
recording_dismiss(): RecordingStatus                // the user has read why capture ended by itself
recording_save(): RecordingStatus                   // the last `save_min` minutes; rejects when there is nothing to save
recording_hold(on: boolean): RecordingStatus        // keeps everything from now on, or stops doing that
recording_discard(): RecordingStatus                // deletes what is in the buffer and not kept
recording_set_settings(settings: RecorderSettings): RecordingStatus
recording_list(): Recording[]                       // what is kept; read again when `kept_rev` changes
recording_open(id: string): Playback                // frames and what is covered, read from the log
recording_frame(id: string, n: number): ArrayBuffer // one JPEG, decrypted in memory
recording_set_forever(id: string, on: boolean): RecordingStatus
recording_delete(id: string): RecordingStatus       // with its footage, except what something else kept shares
recording_edits(id: string): Edited                 // cuts and covered areas, and what a reviewer would get
recording_edit(id: string, change: Change): Edited  // cut, uncut, cover or uncover
recording_erase_cut(id: string): Edited             // deletes the cut pictures for good, wherever they are kept
recording_review_frame(id: string, atMs: number): ArrayBuffer // one JPEG as a reviewer would get it; rejects for anything cut
```

Events (backend → frontend, `listen()` from `@tauri-apps/api/event`):

- `daemon://status` payload `DaemonStatus`. The backend polls every 2 s while a window is visible and every 15 s while
  hidden. Consecutive failures back off up to 60 s. Visible polling emits every result; hidden polling emits only when
  status changes. Commands that change state emit a status after succeeding.
- `app://navigate` payload `{ page: string }` (e.g. `"settings"`).
- `app://action-error` payload `{ title: string, message: string }`: a tray menu command failed.
- `recording://status` payload `RecordingStatus`, after every picture and every change. `rev` grows; drop a lower one.

Daemon bridge rules: the daemon's local API is loopback, authenticated by the `X-Parallax-Secret` header whose value is the
content of `local-api.secret` in the daemon's data dir. The API port and data directory are defined in
`tracker/crates/core/src/paths.rs`; the daemon creates and checks the secret in `tracker/crates/agent/src/api.rs`; the
desktop bridge reads it in `apps/desktop/src-tauri/src/bridge/client.rs`. The secret never goes to the frontend or logs.
Sign-in: the frontend reads the daemon's `signin` value and displays an idle, waiting-code, failed or unknown state. The
app currently has no command or URL from the daemon to start sign-in. The welcome page's "Connect in browser" and
"Pair a device" buttons are disabled; the Settings link routes to the app's local `/welcome?reauth=1` page and does not
start authentication. Do **not** imply that `open_external` can begin sign-in or invent a daemon endpoint.

## Screen recorder

Rust: `src-tauri/src/recorder/`. `replay.rs` has the rules of the buffer, `kept.rs` what stays, `footage.rs` the files and
what they cover, `edit*.rs` cuts and covered areas, `old.rs` recordings from before the buffer, `seal.rs` the encryption, `signals.rs` the tracker's log, `settings.rs` the choices, `windows.rs` the
pictures, and `mod.rs` the commands and threads. Everything but the last two runs in tests with a made-up clock.

Capture:

- One picture every 10 s of the picked screen or window, as JPEG, longest side at most 1920 px. The frame rate is one
  setting, `FRAME_INTERVAL_MS` in `footage.rs`; it does not compile faster than one picture a second, the most the
  capture plan allows for. The pages read it from `interval_ms`. For 10 s after capture
  is turned on, after a resume and when a session begins it is one every 2 s, so a few seconds of work show up. It is a
  timelapse, not video. No sound, no camera, no network, no video encoder. The mouse pointer is not drawn.
- The indicator has loaded and is on the screen before the first picture is taken; if it cannot be shown, nothing is
  captured. Pause and off take effect at once: a picture that was being taken at that moment is thrown away.
- A screen is known by its device, not its number. A picture is dropped when screens are rearranged while it is taken.
  A window is drawn by itself: other windows on top of it are not in the picture, and it is captured while covered.
- A window that refuses capture is not captured when picked itself. In a capture of a whole screen it is black or
  missing, and that is not reported as a gap.
- While the computer is locked or asleep there is nothing to capture. It goes on afterwards, however long that took; the
  first recorder paused after ten minutes without a picture, which would have ended project sessions. Closing the captured window
  ends capture. After a start of the app, capture is always off.
- macOS and Linux: `supported` is false and the page says so.

The buffer:

- Footage is written in segments of a minute: a log and its pictures. A segment that ended longer ago than the buffer is
  long (5, 15 or 30 min, default 15) is deleted, whether capture is on, paused or off. So the buffer never holds more
  than its length and one segment, and turning capture off leaves the rest savable until it is too old.
- Saving first takes a picture of that moment, then keeps the segments of the last minutes. Whole segments are kept, so a
  clip can begin up to a minute earlier than asked. Nothing from before capture was turned on is in it.
- The shortcut (default `Ctrl+Alt+F10`) is registered only while capture is on. If another program has it, the page says so.

What stays (`recordings/kept/<id>.json` names the segments; no footage is copied):

- Clips and "keep everything from now on" stay until the user deletes them.
- Sessions: with `keep_sessions` on, every event of project work in the tracker's local log (`events-*.jsonl`, read
  only) keeps the footage from 10 min before it to 10 min after it, the same reach the counting rule has around an
  event. Signs that follow each other extend one session, so its start stays however long it gets. Events while the
  tracker says nobody is there do not count. Sessions are deleted 7 days after they end, unless the user keeps them.
  Without the tracker no session is recognized, and the page says so.

Cuts and covered areas (`recordings/edits/<run>.bin`, encrypted like the logs):

- They belong to the footage, not to one kept recording. A clip and a session that share a minute share its cuts too.
- Times are Unix ms of the moment on the screen, half-open. The names follow `tracker/docs/submission-contract-v2.md`.
- Covered time lies between two pictures that follow each other. A cut therefore reaches from the last picture that stays
  before it to the first one after it, and overlapping cuts count once. A picture never stands in for a removed one.
- An area is painted over in the pixels, grown to whole blocks of 16, and the JPEG is made anew. It takes no time away. A
  picture of another size than the one it was drawn on, or with nothing left to see, is left out like a cut one.
- The preview is made from `Edited.review` and `recording_review_frame` alone: pictures by time, covered time, cuts, areas
  and gaps. It has no window title, app, project, file name or picture number, and no reason for a gap inside a cut.
- A cut can be undone until its pictures are deleted for good. The user's own pictures are never painted over, so what is
  under an area stays on this computer until that time is cut and deleted, or the recording is.
- When the edits cannot be read there is no preview at all.
- Covered time is not counted time, and nothing here is sent anywhere. Digests, packets and submitting are not built.

Files, in `%LOCALAPPDATA%\app.parallax.desktop\recordings\`:

- The buffer and what is kept may use 4 GB together. When that is full the oldest of the buffer goes first, then capture
  ends and says why. Nothing kept is deleted to make room.
- Pictures, logs and project names are encrypted with Windows DPAPI for the user's account. Windows holds the keys, and
  each entry is bound to its place, so moving or changing files does not go unnoticed. This keeps out other accounts and
  whoever has only the disk. It does **not** keep out programs the user runs themselves. Which segments a kept thing
  has and when it was made is readable, so that it can still expire and be deleted when the keys are gone.
- Recordings of the first recorder, plain folders in `recordings\`, are encrypted and listed as kept at the next start of
  the app, and the plain files are deleted once that worked.
- A picture is forced to the disk before the log speaks of it, and the log within a few seconds. After a crash
  everything up to then can be read, the recording is marked
  as cut off, and what is still young enough can be saved. Quitting the app deletes the buffer.
- Captured time comes from the log alone. Two pictures cover the time between them only when they are close enough
  together; everything else is a gap with its reason: asleep, locked, window hidden, capture refused by the window,
  window not responding, screen disconnected, blank picture, picture failed, late or lost since. A gap is never filled in.

Where the idea comes from: Hack Club's [Lapse](https://github.com/hackclub/lapse) (MIT, read at `2b4b57f`) and the
[Lookout](https://github.com/hackclub/lookout) recorder it uses (AGPL-3.0, read at `b4e3b7d`). The 10 s between pictures
and a minute played in a second follow Lookout. No code was copied from either.

## Data for the pages

The dashboard and project views are intended to use `/api/app/dashboard` and `/api/app/project`, whose types are mirrored
from `site/src/app/api.ts`. Prompts and Settings mirror `/api/app/prompts` and `/api/app/settings`, as described in
`src/lib/data/extra.ts`. None of these sources makes a request yet. How the app will authenticate to those routes is an
**open decision** (browser session vs. a token read path). Therefore:

- `src/lib/data/source.ts` exports a `DataSource` interface and a `mockSource`; dashboard and project pages use clearly
  labelled sample data by default. Its `httpSource` is a typed stub that throws "not connected yet". The additional
  pages use the sample source in `src/lib/data/extra.ts`; its HTTP source is also a stub.
- The live daemon bridge supplies device status. The tray window shows daemon `today_secs` as "this device"; it is not
  an account total.

## Checks

- Frontend: `npm run check` and `npm run build` in `apps/desktop`.
- Rust, from `apps/desktop/src-tauri`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.

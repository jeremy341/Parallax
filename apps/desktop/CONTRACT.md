# Parallax desktop app: contract

The seams between the Rust side (`src-tauri/`) and the frontend (`src/`). Looks are in [DESIGN.md](DESIGN.md).

## Ground rules

- The app is a shell around the existing daemon. It does not change the counting rules, the daemon, the server or the database.
- Stack: Tauri 2 + SvelteKit (Svelte 5 runes, `adapter-static`, SPA mode, Vite, TypeScript strict).
- No AI models or inference. Counted time and agent time are never added. Recording is planned, not built: no capture code.
- Every state that can fail (daemon missing, not signed in, token rejected, server unreachable, update required, tracking
  error) has a visible, worded state. No numbers that are not real outside clearly labelled sample data.
- Navigation, in order: Today, Projects, Trends, Languages & Tools, Habits, Prompts, Computers, Settings, Recording (TBA).

Dev: `npm run dev` (Vite on fixed port 1420) or `npm run tauri dev`. Build: `npm run build`, output in `build/`.

## Application windows

| label | url | purpose | size |
|---|---|---|---|
| `tray` | `/tray` | small status window next to the tray icon, no decorations, always on top, hidden on blur | 360×460, fixed |
| `main` | `/` | full window, created on demand (`create: false`), custom titlebar (no OS decorations), centered | 1280×820, min 760×520 |

- Closing `main` (X) **hides to tray**; the app keeps running; the daemon keeps running on its own regardless.
- Tray icon click: toggle `tray` window. Tray menu: a status line, Open Parallax, Pause (30 min / 1 h / until tomorrow),
  Resume, Turn tracking off / on, Quit. A command that fails opens the tray window with the reason.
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
quit_app(): void                                    // quits the app, NOT the daemon
```

Events (backend → frontend, `listen()` from `@tauri-apps/api/event`):

- `daemon://status` payload `DaemonStatus`. The backend polls every 2 s while a window is visible and every 15 s while
  hidden. Consecutive failures back off up to 60 s. Visible polling emits every result; hidden polling emits only when
  status changes. Commands that change state emit a status after succeeding.
- `app://navigate` payload `{ page: string }` (e.g. `"settings"`).
- `app://action-error` payload `{ title: string, message: string }`: a tray menu command failed.

Daemon bridge rules: the daemon's local API is loopback, authenticated by the `X-Parallax-Secret` header whose value is the
content of `local-api.secret` in the daemon's data dir. The API port and data directory are defined in
`tracker/crates/core/src/paths.rs`; the daemon creates and checks the secret in `tracker/crates/agent/src/api.rs`; the
desktop bridge reads it in `apps/desktop/src-tauri/src/bridge/client.rs`. The secret never goes to the frontend or logs.
Sign-in: the frontend reads the daemon's `signin` value and displays an idle, waiting-code, failed or unknown state. The
app currently has no command or URL from the daemon to start sign-in. The welcome page's "Connect in browser" and
"Pair a device" buttons are disabled; the Settings link routes to the app's local `/welcome?reauth=1` page and does not
start authentication. Do **not** imply that `open_external` can begin sign-in or invent a daemon endpoint.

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

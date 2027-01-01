/**
 * The only door between the UI and the Rust side (apps/desktop/CONTRACT.md, "IPC").
 *
 * In the app window every function calls a Tauri command. In a plain browser (`npm run dev`, screenshots)
 * `window.__TAURI_INTERNALS__` is missing and a MOCK DAEMON answers instead. The mock is deliberately loud:
 * `isMock` is true, the shell shows a "Mock daemon" badge, and nothing here talks to a real tracker.
 *
 * Pick a mock state with
 * `?mock=ok|down|missing|refused|paused|off|signedout|pairing|local|rejected|update|required|error|uploaderr`.
 * It is remembered in sessionStorage so client-side navigation keeps it. Proof requests have states of their own, see
 * `proof/mock.ts`.
 */
import type { LocalReport } from './data/local';
import { mockLocalReport } from './data/local-mock';
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { mockRecorder } from './recording/mock';
import { mockProof } from './proof/mock';
import { mockSnapshots } from './extras/snapshot-mock';
import { mockTimer } from './extras/timer-mock';
import { mockNotes } from './extras/notes-mock';
import { mockSearch } from './extras/search-mock';
import type { AlertPrefs, Timelapse, SearchFound, SearchQuery, Notes, PauseShortcut, Snapshot, SnapshotSettings, TimerLengths, TimerMode, TimerState } from './extras/types';
import type { Checks, Prepared, Sending } from './proof/types';
import type { Change, Edited, Playback, RecorderSettings, Recording, RecordingSource, RecordingStatus } from './recording/types';

export type DaemonStatus = {
  reachable: boolean;
  installed: boolean;
  version: string | null;
  local_only: boolean;
  focus: string | null;
  idle: string | null;
  /** Counted seconds on THIS device only. Never the account total. */
  today_secs: number;
  /** unix seconds */
  paused_until: number | null;
  tracking_off: boolean;
  tracking_error: boolean;
  /** Whether what known windows are for is noted; null when the tracker has no such setting. */
  window_kinds: boolean | null;
  /** Whether the programs in front are kept on this computer; null from a tracker that can't. */
  programs: boolean | null;
  /** Why the tracker cannot write its log, while it cannot. */
  save_error: string | null;
  username: string | null;
  server: string | null;
  /** unix seconds */
  last_upload: number | null;
  upload_error: string | null;
  token_rejected: boolean;
  update: string | null;
  update_required: boolean;
  update_min_version: string | null;
  update_latest_version: string | null;
  /** The daemon's own value, passed through untouched: "idle" | { waiting: { code } } | { failed: { reason } } */
  signin: unknown;
  /** Something should have answered but could not be read. The tracker may well be running. */
  problem?: string | null;
};

export type AppInfo = {
  app_version: string;
  os: 'windows' | 'macos' | 'linux';
  arch: string;
  autostart: boolean;
  install_dir: string | null;
};

export type PauseDuration = 'half_hour' | 'hour' | 'tomorrow';

/** The app's own update. `off` is a build that does not update itself. `version` is the newer one. */
export type AppUpdate = {
  state: 'off' | 'unknown' | 'checking' | 'current' | 'downloading' | 'ready' | 'failed';
  version: string | null;
};

export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
export const isMock = !isTauri;

// ---------------------------------------------------------------------------------------------------------------
// Mock daemon (browser only)
// ---------------------------------------------------------------------------------------------------------------

export const MOCK_STATES = [
  'ok',
  'down',
  'missing',
  'refused',
  'paused',
  'off',
  'signedout',
  'pairing',
  'local',
  'rejected',
  'update',
  'required',
  'error',
  'uploaderr'
] as const;
export type MockName = (typeof MOCK_STATES)[number];

const nowSecs = () => Date.now() / 1000;
const MOCK_KEY = 'parallax.mock';

function readMockName(): MockName {
  if (typeof window === 'undefined') return 'ok';
  const q = new URLSearchParams(window.location.search).get('mock');
  if (q && (MOCK_STATES as readonly string[]).includes(q)) {
    sessionStorage.setItem(MOCK_KEY, q);
    return q as MockName;
  }
  const saved = sessionStorage.getItem(MOCK_KEY);
  return saved && (MOCK_STATES as readonly string[]).includes(saved) ? (saved as MockName) : 'ok';
}

/** SAMPLE values: made up so the states can be drawn. They never leave the browser mock. */
function baseMock(): DaemonStatus {
  return {
    reachable: true,
    installed: true,
    version: '0.1.19',
    local_only: false,
    focus: 'Code',
    idle: null,
    today_secs: 14_832,
    paused_until: null,
    tracking_off: false,
    tracking_error: false,
    window_kinds: false,
    programs: true,
    save_error: null,
    username: 'sample-user',
    server: 'https://parallax.example',
    last_upload: nowSecs() - 95,
    upload_error: null,
    token_rejected: false,
    update: null,
    update_required: false,
    update_min_version: null,
    update_latest_version: null,
    signin: 'idle'
  };
}

function mockFor(name: MockName): DaemonStatus {
  const s = baseMock();
  switch (name) {
    case 'down':
      return { ...s, reachable: false, version: null, focus: null, today_secs: 0, last_upload: null };
    case 'missing':
      return { ...s, reachable: false, installed: false, version: null, focus: null, today_secs: 0, last_upload: null };
    case 'refused':
      return {
        ...mockFor('down'),
        problem: "The tracker refused this app's local secret. Another account on this computer may be running it."
      };
    case 'paused':
      return { ...s, paused_until: nowSecs() + 27 * 60 };
    case 'off':
      return { ...s, tracking_off: true };
    case 'signedout':
      return { ...s, username: null, server: null, last_upload: null, signin: 'idle' };
    case 'pairing':
      return { ...s, username: null, server: null, last_upload: null, signin: { waiting: { code: 'SAMPLE-CODE' } } };
    case 'local':
      return { ...s, local_only: true, username: null, server: null, last_upload: null };
    case 'rejected':
      return { ...s, token_rejected: true, upload_error: null, last_upload: nowSecs() - 3 * 3600 };
    case 'update':
      return { ...s, update: 'A new version is ready to install.', update_latest_version: '0.1.24' };
    case 'required':
      return {
        ...s,
        update_required: true,
        update_min_version: '0.1.22',
        update_latest_version: '0.1.24'
      };
    case 'error':
      return { ...s, tracking_off: true, tracking_error: true };
    case 'uploaderr':
      return { ...s, upload_error: 'The server did not answer (timeout after 30 s).', last_upload: nowSecs() - 41 * 60 };
    default:
      return s;
  }
}

let mockName: MockName = 'ok';
let mockStatus: DaemonStatus = baseMock();
let mockReady = false;
const mockListeners = new Set<(s: DaemonStatus) => void>();

function mockInit() {
  if (mockReady) return;
  mockReady = true;
  mockName = readMockName();
  mockStatus = mockFor(mockName);
}

function mockEmit() {
  for (const fn of mockListeners) fn({ ...mockStatus });
}

function mockTick(): DaemonStatus {
  if (mockStatus.paused_until && mockStatus.paused_until <= nowSecs()) mockStatus = { ...mockStatus, paused_until: null };
  return mockStatus;
}

/** Browser only: switch the mock state at runtime (used by the Mock badge in the shell and tray). */
export function setMockState(name: MockName) {
  mockInit();
  mockName = name;
  sessionStorage.setItem(MOCK_KEY, name);
  mockStatus = mockFor(name);
  mockEmit();
}

export function currentMockState(): MockName {
  mockInit();
  return mockName;
}

function pauseUntil(d: PauseDuration): number {
  const now = new Date();
  if (d === 'half_hour') return now.getTime() / 1000 + 30 * 60;
  if (d === 'hour') return now.getTime() / 1000 + 60 * 60;
  const t = new Date(now);
  t.setDate(t.getDate() + 1);
  t.setHours(0, 0, 0, 0); // the tracker ends this pause at the next local midnight
  return t.getTime() / 1000;
}

// ---------------------------------------------------------------------------------------------------------------
// Public API: same names as the Rust commands
// ---------------------------------------------------------------------------------------------------------------

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    // Tauri rejects with the plain string the Rust side returned.
    throw new Error(typeof e === 'string' ? e : e instanceof Error ? e.message : 'The app could not complete that.');
  }
}

export async function daemonStatus(): Promise<DaemonStatus> {
  if (isMock) {
    mockInit();
    return { ...mockTick() };
  }
  return call<DaemonStatus>('daemon_status');
}

export async function daemonPause(duration: PauseDuration): Promise<DaemonStatus> {
  if (isMock) {
    mockInit();
    if (!mockStatus.reachable) throw new Error('The tracker is not running.');
    if (mockStatus.tracking_off) throw new Error('Turn tracking on before pausing or resuming.');
    mockStatus = { ...mockStatus, paused_until: pauseUntil(duration) };
    mockEmit();
    return { ...mockStatus };
  }
  return call<DaemonStatus>('daemon_pause', { duration });
}

export async function daemonResume(): Promise<DaemonStatus> {
  if (isMock) {
    mockInit();
    if (!mockStatus.reachable) throw new Error('The tracker is not running.');
    mockStatus = { ...mockStatus, paused_until: null };
    mockEmit();
    return { ...mockStatus };
  }
  return call<DaemonStatus>('daemon_resume');
}

export async function daemonSetTracking(on: boolean): Promise<DaemonStatus> {
  if (isMock) {
    mockInit();
    if (!mockStatus.reachable) throw new Error('The tracker is not running.');
    mockStatus = { ...mockStatus, tracking_off: !on, tracking_error: on ? false : mockStatus.tracking_error };
    mockEmit();
    return { ...mockStatus };
  }
  return call<DaemonStatus>('daemon_set_tracking', { on });
}

export async function daemonSetWindowKinds(on: boolean): Promise<DaemonStatus> {
  if (isMock) {
    mockInit();
    if (!mockStatus.reachable) throw new Error('The tracker is not running.');
    mockStatus = { ...mockStatus, window_kinds: on };
    mockEmit();
    return { ...mockStatus };
  }
  return call<DaemonStatus>('daemon_set_window_kinds', { on });
}

/** One day of the programs kept on this computer (tracker/docs/programs-in-front.md). */
export type ProgramDay = {
  on: boolean;
  date: string;
  /** Whether any day at all has something kept. */
  any: boolean;
  rows: { hour: number; program: string; project: string | null; seconds: number }[];
};

export async function daemonSetPrograms(on: boolean): Promise<DaemonStatus> {
  if (isMock) {
    mockInit();
    if (!mockStatus.reachable) throw new Error('The tracker is not running.');
    mockStatus = { ...mockStatus, programs: on };
    mockEmit();
    return { ...mockStatus };
  }
  return call<DaemonStatus>('daemon_set_programs', { on });
}

let mockDeleted = false;

export async function daemonDeletePrograms(): Promise<DaemonStatus> {
  if (isMock) {
    mockInit();
    if (!mockStatus.reachable) throw new Error('The tracker is not running.');
    mockDeleted = true;
    return { ...mockStatus };
  }
  return call<DaemonStatus>('daemon_delete_programs');
}

/** SAMPLE values, for the browser mock alone. */
function mockPrograms(date: string): ProgramDay {
  const rows: ProgramDay['rows'] = [];
  const add = (hour: number, program: string, minutes: number, project: string | null = null) =>
    rows.push({ hour, program, project, seconds: minutes * 60 });
  if (!mockDeleted) {
    add(9, 'VS Code', 41, 'sample-user/site');
    add(9, 'Chrome', 9);
    add(10, 'Windows Terminal', 22, 'sample-user/site');
    add(10, 'VS Code', 26, 'sample-user/site');
    add(14, 'VS Code', 34, 'sample-user/parallax');
    add(14, 'Chrome', 12);
    add(14, 'Discord', 3);
  }
  return { on: mockStatus.programs === true, date, any: !mockDeleted, rows };
}

export async function daemonPrograms(date: string): Promise<ProgramDay> {
  if (isMock) {
    mockInit();
    if (!mockStatus.reachable) throw new Error('The tracker is not running.');
    return mockPrograms(date);
  }
  return call<ProgramDay>('daemon_programs', { date });
}

export async function daemonStart(): Promise<DaemonStatus> {
  if (isMock) {
    mockInit();
    if (!mockStatus.installed) throw new Error('The tracker is not installed on this computer.');
    mockStatus = mockFor('ok');
    mockEmit();
    return { ...mockStatus };
  }
  return call<DaemonStatus>('daemon_start');
}

export async function appInfo(): Promise<AppInfo> {
  if (isMock) {
    return { app_version: '0.1.0 (mock)', os: 'windows', arch: 'x86_64', autostart: false, install_dir: null };
  }
  return call<AppInfo>('app_info');
}

export async function setAutostart(on: boolean): Promise<AppInfo> {
  if (isMock) return { ...(await appInfo()), autostart: on };
  return call<AppInfo>('set_autostart', { on });
}

export async function updateStatus(): Promise<AppUpdate> {
  return isMock ? { state: 'off', version: null } : call<AppUpdate>('update_status');
}

export async function updateCheck(): Promise<AppUpdate> {
  return isMock ? { state: 'off', version: null } : call<AppUpdate>('update_check');
}

/** Restarts the app into the downloaded version. */
export async function updateInstall(): Promise<void> {
  if (!isMock) await call('update_install');
}

export async function onAppUpdate(cb: (s: AppUpdate) => void): Promise<UnlistenFn> {
  if (isMock) return () => {};
  return listen<AppUpdate>('app://update', (event) => cb(event.payload));
}

/** Whether Windows is told to notify about new picture requests. */
export async function noticeGet(): Promise<boolean> {
  return isMock ? true : call('notice_get');
}

export async function noticeSet(on: boolean): Promise<boolean> {
  return isMock ? on : call('notice_set', { on });
}

let mockAlerts: AlertPrefs = { target: false, target_min: 240, breaks: false, break_after_min: 50, summary: false, summary_hour: 18, stopped: false };

/** The app's own alerts (Settings, App). */
export async function alertsGet(): Promise<AlertPrefs> {
  if (!isMock) return call('alerts_get');
  // `?alerts=on` shows them turned on.
  if (typeof location !== 'undefined' && new URLSearchParams(location.search).get('alerts') === 'on') {
    mockAlerts = { ...mockAlerts, target: true, breaks: true, summary: true, stopped: true };
  }
  return mockAlerts;
}

export async function alertsSet(alerts: AlertPrefs): Promise<AlertPrefs> {
  return isMock ? (mockAlerts = alerts) : call('alerts_set', { alerts });
}

let mockFloat = false;

/** Whether the small floating window is on (Settings, App). */
export async function floatGet(): Promise<boolean> {
  return isMock ? mockFloat : call('float_get');
}

export async function floatSet(on: boolean): Promise<boolean> {
  return isMock ? (mockFloat = on) : call('float_set', { on });
}

let mockPauseKeys: PauseShortcut = { shortcut: null, duration: 'half_hour', choices: ['Ctrl+Alt+F9', 'Ctrl+Alt+F11', 'Ctrl+Shift+F11'], problem: null };

/** The global shortcut that pauses and resumes tracking (Settings, App). */
export async function pauseShortcutGet(): Promise<PauseShortcut> {
  return isMock ? mockPauseKeys : call('pause_shortcut_get');
}

export async function pauseShortcutSet(shortcut: string | null, duration: PauseShortcut['duration']): Promise<PauseShortcut> {
  return isMock ? (mockPauseKeys = { ...mockPauseKeys, shortcut, duration }) : call('pause_shortcut_set', { shortcut, duration });
}

/** The notes of `parallax note`, for the day timeline. */
export async function notesList(): Promise<Notes> {
  return isMock ? mockNotes.list() : call('notes_list');
}

export async function noteAdd(text: string, project: string | null): Promise<Notes> {
  return isMock ? mockNotes.add(text, project) : call('note_add', { text, project });
}

export async function noteDelete(id: number): Promise<Notes> {
  return isMock ? mockNotes.delete(id) : call('note_delete', { id });
}

/** Search over every day this computer has. */
export async function search(query: SearchQuery): Promise<SearchFound> {
  return isMock ? mockSearch(query) : call('search', { query });
}

const mockLapses = new Map<string, Timelapse>();

/** The sped-up video of a kept recording. The browser only pretends to make one. */
export async function timelapseGet(id: string): Promise<Timelapse | null> {
  return isMock ? (mockLapses.get(id) ?? null) : call('recording_timelapse_get', { id });
}

export async function timelapseMake(id: string, speed: number): Promise<Timelapse> {
  if (!isMock) return call('recording_timelapse_make', { id, speed });
  const seconds = (await recordingEdits(id)).review.covered_ms / 1000 / speed;
  const made: Timelapse = { id, speed, seconds, bytes: Math.round(seconds * 180_000), path: `${id}.mp4` };
  mockLapses.set(id, made);
  return made;
}

export async function timelapseDelete(id: string): Promise<void> {
  if (isMock) return void mockLapses.delete(id);
  return call('recording_timelapse_delete', { id });
}

export async function timelapseOpenFolder(): Promise<void> {
  if (!isMock) return call('recording_timelapse_open_folder');
}

export async function openMainWindow(page?: string): Promise<void> {
  if (isMock) {
    window.location.assign('/' + (page ?? 'today').replace(/^\//, ''));
    return;
  }
  return call<void>('open_main_window', { page });
}

export async function hideTrayWindow(): Promise<void> {
  if (isMock) return;
  return call<void>('hide_tray_window');
}

export async function openExternal(url: string): Promise<void> {
  if (isMock) {
    window.open(url, '_blank', 'noopener,noreferrer');
    return;
  }
  return call<void>('open_external', { url });
}

export async function windowMinimize(): Promise<void> {
  if (isMock) return;
  return call<void>('window_minimize');
}

export async function windowToggleMaximize(): Promise<void> {
  if (isMock) return;
  return call<void>('window_toggle_maximize');
}

export async function windowCloseToTray(): Promise<void> {
  if (isMock) return;
  return call<void>('window_close_to_tray');
}

export async function quitApp(): Promise<void> {
  if (isMock) return;
  return call<void>('quit_app');
}

// ---------------------------------------------------------------------------------------------------------------
// The tracker's own report of this computer (data/local.ts). Reads only.
// ---------------------------------------------------------------------------------------------------------------

export async function localReport(): Promise<LocalReport> {
	return isMock ? mockLocalReport() : call('local_report');
}

// ---------------------------------------------------------------------------------------------------------------
// Screen recorder. Nothing here turns capture on except `recordingStart`, which needs a source the user picked.
// ---------------------------------------------------------------------------------------------------------------

export async function recordingStatus(): Promise<RecordingStatus> {
  return isMock ? mockRecorder.status() : call('recording_status');
}

/** Screens and windows by name. Takes no picture. */
export async function recordingSources(): Promise<RecordingSource[]> {
  return isMock ? mockRecorder.sources() : call('recording_sources');
}

export async function recordingStart(source: string): Promise<RecordingStatus> {
  return isMock ? mockRecorder.start(source) : call('recording_start', { source });
}

export async function recordingPause(): Promise<RecordingStatus> {
  return isMock ? mockRecorder.pause() : call('recording_pause');
}

export async function recordingResume(): Promise<RecordingStatus> {
  return isMock ? mockRecorder.resume() : call('recording_resume');
}

export async function recordingStop(): Promise<RecordingStatus> {
  return isMock ? mockRecorder.stop() : call('recording_stop');
}

export async function recordingDismiss(): Promise<RecordingStatus> {
  return isMock ? mockRecorder.dismiss() : call('recording_dismiss');
}

/** Saves the last minutes out of the buffer, as many as the settings say. */
export async function recordingSave(): Promise<RecordingStatus> {
  return isMock ? mockRecorder.save() : call('recording_save');
}

/** Keeps everything from now on, or stops doing that. */
export async function recordingHold(on: boolean): Promise<RecordingStatus> {
  return isMock ? mockRecorder.hold(on) : call('recording_hold', { on });
}

/** Deletes what is in the buffer and not kept. */
export async function recordingDiscard(): Promise<RecordingStatus> {
  return isMock ? mockRecorder.discard() : call('recording_discard');
}

export async function recordingSetSettings(settings: RecorderSettings): Promise<RecordingStatus> {
  return isMock ? mockRecorder.setSettings(settings) : call('recording_set_settings', { settings });
}

/** Everything kept, newest first. */
export async function recordingList(): Promise<Recording[]> {
  return isMock ? mockRecorder.list() : call('recording_list');
}

export async function recordingOpen(id: string): Promise<Playback> {
  return isMock ? mockRecorder.open(id) : call('recording_open', { id });
}

/** A picture is a PNG or a JPEG file, told apart by its first byte. */
function pictureBlob(file: ArrayBuffer): Blob {
  return new Blob([file], { type: new Uint8Array(file, 0, 1)[0] === 0x89 ? 'image/png' : 'image/jpeg' });
}

export async function recordingFrame(id: string, n: number): Promise<Blob> {
  if (isMock) return mockRecorder.picture(id, n);
  return pictureBlob(await call<ArrayBuffer>('recording_frame', { id, n }));
}

/** Whether a recording stays until it is deleted, or goes on its date. */
export async function recordingSetForever(id: string, on: boolean): Promise<RecordingStatus> {
  return isMock ? mockRecorder.setForever(id, on) : call('recording_set_forever', { id, on });
}

export async function recordingDelete(id: string): Promise<RecordingStatus> {
  return isMock ? mockRecorder.delete(id) : call('recording_delete', { id });
}

/** The cuts and covered areas of a recording, and what a reviewer would get of it. Sends nothing. */
export async function recordingEdits(id: string): Promise<Edited> {
  return isMock ? mockRecorder.edits(id) : call('recording_edits', { id });
}

export async function recordingEdit(id: string, change: Change): Promise<Edited> {
  return isMock ? mockRecorder.edit(id, change) : call('recording_edit', { id, change });
}

/** Deletes the pictures inside the cuts for good. */
export async function recordingEraseCut(id: string): Promise<Edited> {
  return isMock ? mockRecorder.eraseCut(id) : call('recording_erase_cut', { id });
}

/** A picture as a reviewer would get it, by its time. One that was cut is refused. */
export async function recordingReviewFrame(id: string, at_ms: number): Promise<Blob> {
  if (isMock) return mockRecorder.reviewPicture(id, at_ms);
  return pictureBlob(await call<ArrayBuffer>('recording_review_frame', { id, atMs: at_ms }));
}

// ---------------------------------------------------------------------------------------------------------------
// Proof requests. The page only ever names a request: which pictures are sent is worked out on the Rust side.
// ---------------------------------------------------------------------------------------------------------------

/** The mock follows the daemon mock: no account, no checks. */
function mockChecks(checks: () => Checks): Checks {
  mockInit();
  if (mockStatus.problem || !mockStatus.reachable) throw new Error('The tracker is not running or did not answer.');
  if (mockStatus.local_only) return { state: 'unsupported', on: false, requests: [], sending: null };
  if (!mockStatus.username) return { state: 'signed_out', on: false, requests: [], sending: null };
  return checks();
}

export async function proofList(): Promise<Checks> {
  return isMock ? mockChecks(mockProof.list) : call('proof_list');
}

export async function proofSet(on: boolean): Promise<Checks> {
  return isMock ? mockChecks(() => mockProof.set(on)) : call('proof_set', { on });
}

/** What would be sent for a request. Sends nothing. */
export async function proofPrepare(id: number): Promise<Prepared> {
  return isMock ? mockProof.prepare(id) : call('proof_prepare', { id });
}

/** One picture as the very bytes that would be sent. */
export async function proofPicture(id: number, at_ms: number): Promise<Blob> {
  if (isMock) return mockProof.picture(id, at_ms);
  return pictureBlob(await call<ArrayBuffer>('proof_picture', { id, atMs: at_ms }));
}

export async function proofSend(id: number, version: string): Promise<Sending> {
  return isMock ? mockProof.send(id) : call('proof_send', { id, version });
}

export async function proofWithdraw(id: number): Promise<Checks> {
  return isMock ? mockProof.withdraw(id) : call('proof_withdraw', { id });
}

/** `proof://sending`: how far a send is. */
export async function onProofSending(cb: (s: Sending) => void): Promise<UnlistenFn> {
  if (isMock) return mockProof.listen(cb);
  return listen<Sending>('proof://sending', (e) => cb(e.payload));
}

// ---------------------------------------------------------------------------------------------------------------
// Devlog snapshots. Taken only when asked, shown before they are kept, kept on this computer.
// ---------------------------------------------------------------------------------------------------------------

export async function snapshotSettings(): Promise<SnapshotSettings> {
  return isMock ? mockSnapshots.settings() : call('snapshot_settings');
}

export async function snapshotSetSettings(shortcut: string | null, takes: SnapshotSettings['takes'], introSeen: boolean): Promise<SnapshotSettings> {
  return isMock ? mockSnapshots.setSettings(shortcut, takes, introSeen) : call('snapshot_set_settings', { shortcut, takes, introSeen });
}

/** Takes one picture of a screen or window and holds it. Nothing is kept until `snapshotKeep`. */
export async function snapshotTake(source: string): Promise<Snapshot> {
  return isMock ? mockSnapshots.take(source) : call('snapshot_take', { source });
}

export async function snapshotPending(): Promise<Snapshot | null> {
  return isMock ? mockSnapshots.pending() : call('snapshot_pending');
}

export async function snapshotPendingPicture(): Promise<Blob> {
  return isMock ? mockSnapshots.pendingPicture() : pictureBlob(await call<ArrayBuffer>('snapshot_pending_picture'));
}

export async function snapshotKeep(note: string): Promise<Snapshot> {
  return isMock ? mockSnapshots.keep(note) : call('snapshot_keep', { note });
}

export async function snapshotDiscard(): Promise<void> {
  return isMock ? mockSnapshots.discard() : call('snapshot_discard');
}

/** Everything kept, newest first. */
export async function snapshotList(): Promise<Snapshot[]> {
  return isMock ? mockSnapshots.list() : call('snapshot_list');
}

export async function snapshotPicture(id: string): Promise<Blob> {
  return isMock ? mockSnapshots.picture(id) : pictureBlob(await call<ArrayBuffer>('snapshot_picture', { id }));
}

export async function snapshotDelete(id: string): Promise<void> {
  return isMock ? mockSnapshots.delete(id) : call('snapshot_delete', { id });
}

/** Puts a copy into the Downloads folder and says where. */
export async function snapshotSaveCopy(id: string): Promise<string> {
  return isMock ? mockSnapshots.saveCopy(id) : call('snapshot_save_copy', { id });
}

export async function snapshotOpenFolder(): Promise<void> {
  return isMock ? mockSnapshots.openFolder() : call('snapshot_open_folder');
}

/** `snapshot://pending`: a picture was taken with the shortcut and waits to be kept. */
export async function onSnapshotPending(cb: () => void): Promise<UnlistenFn> {
  if (isMock) return () => {};
  return listen('snapshot://pending', () => cb());
}

// ---------------------------------------------------------------------------------------------------------------
// The focus timer. It runs in the app, not in a page, and changes nothing in counted time.
// ---------------------------------------------------------------------------------------------------------------

export async function timerState(): Promise<TimerState> {
  return isMock ? mockTimer.state() : call('timer_state');
}

export async function timerStart(mode: TimerMode): Promise<TimerState> {
  return isMock ? mockTimer.start(mode) : call('timer_start', { mode });
}

export async function timerPause(): Promise<TimerState> {
  return isMock ? mockTimer.pause() : call('timer_pause');
}

export async function timerResume(): Promise<TimerState> {
  return isMock ? mockTimer.resume() : call('timer_resume');
}

export async function timerStop(): Promise<TimerState> {
  return isMock ? mockTimer.stop() : call('timer_stop');
}

/** From a break straight to the next focus block. */
export async function timerSkip(): Promise<TimerState> {
  return isMock ? mockTimer.skip() : call('timer_skip');
}

export async function timerSetLengths(lengths: TimerLengths): Promise<TimerState> {
  return isMock ? mockTimer.setLengths(lengths) : call('timer_set_lengths', { lengths });
}

/** `timer://state`: a phase ended or something changed the timer. */
export async function onTimerState(cb: (s: TimerState) => void): Promise<UnlistenFn> {
  if (isMock) return () => {};
  return listen<TimerState>('timer://state', (e) => cb(e.payload));
}

// ---------------------------------------------------------------------------------------------------------------
// Events
// ---------------------------------------------------------------------------------------------------------------

/** `daemon://status`: every 2 s while a window is visible, and right after any command that changes state. */
export async function onDaemonStatus(cb: (s: DaemonStatus) => void): Promise<UnlistenFn> {
  if (isMock) {
    mockInit();
    mockListeners.add(cb);
    // The real backend ticks; the mock ticks too so a pause expires on screen.
    const id = window.setInterval(() => cb({ ...mockTick() }), 2000);
    return () => {
      mockListeners.delete(cb);
      window.clearInterval(id);
    };
  }
  return listen<DaemonStatus>('daemon://status', (e) => cb(e.payload));
}

/** `recording://status`: after every frame and every change of the recorder. */
export async function onRecordingStatus(cb: (s: RecordingStatus) => void): Promise<UnlistenFn> {
  if (isMock) return mockRecorder.listen(cb);
  return listen<RecordingStatus>('recording://status', (e) => cb(e.payload));
}

/** `app://action-error`: a tray menu command failed, and the menu has no place to say so. */
export async function onActionError(cb: (title: string, message: string) => void): Promise<UnlistenFn> {
  if (isMock) return () => {};
  type ActionError = { title: string; message: string };
  const stop = await listen<ActionError>('app://action-error', (e) => cb(e.payload.title, e.payload.message));
  // The failure that opened this window happened before it could listen.
  const missed = await call<ActionError | null>('take_action_error').catch(() => null);
  if (missed) cb(missed.title, missed.message);
  return stop;
}

/** `app://navigate`: the tray menu or a second launch asks the main window to show a page, e.g. "settings". */
export async function onNavigate(cb: (page: string) => void): Promise<UnlistenFn> {
  if (isMock) return () => {};
  return listen<{ page: string }>('app://navigate', (e) => cb(e.payload.page));
}

/** Pull the daemon's sign-in value apart without assuming more than the daemon promises. */
export type SigninView =
  | { kind: 'idle' }
  | { kind: 'waiting'; code: string }
  | { kind: 'failed'; reason: string }
  | { kind: 'unknown' };

export function readSignin(value: unknown): SigninView {
  if (value === 'idle' || value === null || value === undefined) return { kind: 'idle' };
  if (typeof value === 'object') {
    const v = value as Record<string, unknown>;
    const w = v.waiting as { code?: unknown } | undefined;
    if (w && typeof w.code === 'string') return { kind: 'waiting', code: w.code };
    const f = v.failed as { reason?: unknown } | undefined;
    if (f && typeof f.reason === 'string') return { kind: 'failed', reason: f.reason };
  }
  return { kind: 'unknown' };
}

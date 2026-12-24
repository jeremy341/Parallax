/** The recorder of the browser mock (`npm run dev`). It captures nothing: its pictures are drawn here and say so. */
import type { KeptKind, Playback, RecorderSettings, Recording, RecordingSource, RecordingStatus, Stretch } from './types';

const INTERVAL = 10_000;
const LIMIT = 4_000_000_000;
const WEEK = 7 * 24 * 3600_000;

const SOURCES: RecordingSource[] = [
  { id: 'screen:1', kind: 'screen', name: 'Screen 1', app: null, width: 2560, height: 1440, primary: true, minimized: false, excluded: false },
  { id: 'screen:2', kind: 'screen', name: 'Screen 2 (right of the main screen)', app: null, width: 1920, height: 1080, primary: false, minimized: false, excluded: false },
  { id: 'window:1', kind: 'window', name: 'sample-project - Editor', app: 'Editor', width: 1600, height: 900, primary: false, minimized: false, excluded: false },
  { id: 'window:2', kind: 'window', name: 'Sample notes', app: 'Notes', width: 900, height: 700, primary: false, minimized: true, excluded: false },
  { id: 'window:3', kind: 'window', name: 'Sample vault', app: 'KeePassXC', width: 900, height: 700, primary: false, minimized: false, excluded: true }
];

const run = (from: number, to: number) => {
  const out: number[] = [];
  for (let t = from; t <= to; t += INTERVAL) out.push(t);
  return out;
};

function sample(id: string, started_at: number, source: number, kind: KeptKind, projects: string[], times: number[], stretches: Stretch[]): Playback {
  const { kind: surface, name, app } = SOURCES[source];
  const length_ms = stretches.at(-1)?.to_ms ?? 0;
  return {
    recording: {
      id,
      kind,
      projects,
      started_at,
      surface: { kind: surface, name, app },
      frames: times.length,
      length_ms,
      captured_ms: stretches.filter((s) => s.cover === 'captured').reduce((sum, s) => sum + s.to_ms - s.from_ms, 0),
      bytes: times.length * 240_000,
      expires_at: kind === 'session' ? started_at + length_ms + WEEK : null,
      ongoing: false,
      end: null
    },
    frames: times.map((t_ms, i) => ({ n: i + 1, t_ms })),
    stretches
  };
}

let recordings: Playback[] = [
  sample('20261222-141500', Date.now() - 26 * 3600_000, 0, 'session', ['sample-project'], [...run(0, 600_000), ...run(900_000, 1_500_000), ...run(1_800_000, 2_400_000)], [
    { from_ms: 0, to_ms: 600_000, cover: 'captured' },
    { from_ms: 600_000, to_ms: 900_000, cover: 'locked' },
    { from_ms: 900_000, to_ms: 1_500_000, cover: 'captured' },
    { from_ms: 1_500_000, to_ms: 1_504_000, cover: 'edge' },
    { from_ms: 1_504_000, to_ms: 1_800_000, cover: 'paused' },
    { from_ms: 1_800_000, to_ms: 2_400_000, cover: 'captured' }
  ]),
  sample('20261221-091000', Date.now() - 55 * 3600_000, 2, 'clip', [], run(0, 300_000), [{ from_ms: 0, to_ms: 300_000, cover: 'captured' }])
];

let status: RecordingStatus = {
  rev: 1,
  supported: true,
  active: null,
  ended: null,
  buffered_ms: 0,
  saved: null,
  kept_rev: 1,
  used_bytes: 0,
  limit_bytes: LIMIT,
  interval_ms: INTERVAL,
  folder: 'Sample folder. Nothing is stored in the browser.',
  settings: { buffer_min: 15, save_min: 15, shortcut: 'Ctrl+Alt+F10', keep_sessions: true, exclude_apps: ['1Password', 'Bitwarden', 'KeePassXC'] },
  expiring: null,
  shortcut_problem: null
};

const listeners = new Set<(s: RecordingStatus) => void>();
let timer: ReturnType<typeof setInterval> | undefined;

function set(change: Partial<RecordingStatus>): RecordingStatus {
  status = { ...status, ...change, rev: status.rev + 1, used_bytes: recordings.reduce((sum, p) => sum + p.recording.bytes, 0) };
  for (const listener of listeners) listener(status);
  return status;
}

const setActive = (change: Partial<NonNullable<RecordingStatus['active']>>) => set({ active: status.active && { ...status.active, ...change } });

function tick() {
  const a = status.active;
  if (!a || a.paused) return;
  const buffered_ms = Math.min(status.buffered_ms + (a.since_frame_ms === null ? 0 : INTERVAL), status.settings.buffer_min * 60_000);
  set({ buffered_ms, active: { ...a, frames: a.frames + 1, since_frame_ms: 0 } });
}

function picture(id: string, n: number): Promise<Blob> {
  const canvas = document.createElement('canvas');
  [canvas.width, canvas.height] = [1280, 720];
  const c = canvas.getContext('2d')!;
  c.fillStyle = `hsl(${(n * 7) % 360} 18% 88%)`;
  c.fillRect(0, 0, 1280, 720);
  c.fillStyle = '#17191d';
  c.font = '48px sans-serif';
  c.fillText('Sample picture, nothing was captured', 80, 330);
  c.fillText(`${id}, frame ${n}`, 80, 400);
  return new Promise((done, failed) => canvas.toBlob((b) => (b ? done(b) : failed(new Error('No picture'))), 'image/jpeg'));
}

export const mockRecorder = {
  status: () => ({ ...set({}) }),
  sources: () => SOURCES,
  start(source: string) {
    const picked = SOURCES.find((s) => s.id === source);
    if (!picked) throw new Error('That screen or window is no longer there. Pick again.');
    const { kind, name, app } = picked;
    clearInterval(timer);
    timer = setInterval(tick, INTERVAL);
    const active = { id: 'sample', surface: { kind, name, app }, started_at: Date.now(), paused: false, missing: null, private_app: null, frames: 1, since_frame_ms: 0, keeping: [] };
    return set({ active, ended: null });
  },
  pause: () => setActive({ paused: true, since_frame_ms: null }),
  resume: () => setActive({ paused: false, frames: (status.active?.frames ?? 0) + 1, since_frame_ms: 0 }),
  stop() {
    clearInterval(timer);
    return set({ active: null });
  },
  dismiss: () => set({ ended: null }),
  save() {
    const captured_ms = Math.min(status.buffered_ms, status.settings.save_min * 60_000);
    if (!captured_ms) throw new Error('Nothing was captured in that time, so there is nothing to save.');
    const id = `sample-${status.kept_rev}`;
    recordings = [sample(id, Date.now() - captured_ms, 0, 'clip', [], run(0, captured_ms), [{ from_ms: 0, to_ms: captured_ms, cover: 'captured' }]), ...recordings];
    return set({ kept_rev: status.kept_rev + 1, saved: { count: (status.saved?.count ?? 0) + 1, captured_ms, problem: null } });
  },
  hold: (on: boolean) => setActive({ keeping: on ? [{ kind: 'manual', projects: [] }] : [] }),
  discard: () => set({ buffered_ms: 0 }),
  setSettings: (settings: RecorderSettings) => set({ settings: { ...settings, save_min: Math.min(settings.save_min, settings.buffer_min) } }),
  setForever(id: string, on: boolean) {
    const found = recordings.find((p) => p.recording.id === id);
    if (found) found.recording = { ...found.recording, expires_at: on ? null : Date.now() + WEEK };
    return set({ kept_rev: status.kept_rev + 1 });
  },
  list: () => recordings.map((p) => p.recording),
  open(id: string) {
    const found = recordings.find((p) => p.recording.id === id);
    if (!found) throw new Error('That recording no longer exists.');
    return found;
  },
  picture,
  delete(id: string) {
    recordings = recordings.filter((p) => p.recording.id !== id);
    return set({ kept_rev: status.kept_rev + 1 });
  },
  listen(listener: (s: RecordingStatus) => void) {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  }
};

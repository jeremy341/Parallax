/** The recorder of the browser mock (`npm run dev`). It captures nothing: its pictures are drawn here and say so. */
import type { Playback, Recording, RecordingSource, RecordingStatus, Segment } from './types';

const INTERVAL = 10_000;
const LIMIT = 2_000_000_000;

const SOURCES: RecordingSource[] = [
  { id: 'screen:1', kind: 'screen', name: 'Screen 1', app: null, width: 2560, height: 1440, primary: true, minimized: false },
  { id: 'screen:2', kind: 'screen', name: 'Screen 2 (right of the main screen)', app: null, width: 1920, height: 1080, primary: false, minimized: false },
  { id: 'window:1', kind: 'window', name: 'sample-project - Editor', app: 'Editor', width: 1600, height: 900, primary: false, minimized: false },
  { id: 'window:2', kind: 'window', name: 'Sample notes', app: 'Notes', width: 900, height: 700, primary: false, minimized: true }
];

const run = (from: number, to: number) => {
  const out: number[] = [];
  for (let t = from; t <= to; t += INTERVAL) out.push(t);
  return out;
};

function sample(id: string, started_at: number, source: number, end: Recording['end'], times: number[], segments: Segment[]): Playback {
  const captured = segments.filter((s) => s.cover === 'captured').reduce((sum, s) => sum + s.to_ms - s.from_ms, 0);
  const { kind, name, app } = SOURCES[source];
  return {
    recording: {
      id,
      started_at,
      surface: { kind, name, app },
      frames: times.length,
      length_ms: segments.at(-1)?.to_ms ?? 0,
      captured_ms: captured,
      bytes: times.length * 240_000,
      end
    },
    frames: times.map((t_ms, i) => ({ n: i + 1, t_ms })),
    segments
  };
}

let recordings: Playback[] = [
  sample('20261222-141500', Date.now() - 26 * 3600_000, 0, 'user', [...run(0, 600_000), ...run(900_000, 1_500_000), ...run(1_800_000, 2_400_000)], [
    { from_ms: 0, to_ms: 600_000, cover: 'captured' },
    { from_ms: 600_000, to_ms: 900_000, cover: 'locked' },
    { from_ms: 900_000, to_ms: 1_500_000, cover: 'captured' },
    { from_ms: 1_500_000, to_ms: 1_504_000, cover: 'edge' },
    { from_ms: 1_504_000, to_ms: 1_800_000, cover: 'paused' },
    { from_ms: 1_800_000, to_ms: 2_400_000, cover: 'captured' }
  ]),
  sample('20261221-091000', Date.now() - 55 * 3600_000, 2, 'window_closed', run(0, 300_000), [{ from_ms: 0, to_ms: 300_000, cover: 'captured' }])
];

let status: RecordingStatus = {
  rev: 1,
  supported: true,
  active: null,
  ended: null,
  used_bytes: 0,
  limit_bytes: LIMIT,
  interval_ms: INTERVAL,
  folder: 'Sample folder. Nothing is stored in the browser.'
};

const listeners = new Set<(s: RecordingStatus) => void>();
let timer: ReturnType<typeof setInterval> | undefined;

function set(active: RecordingStatus['active']): RecordingStatus {
  status = { ...status, rev: status.rev + 1, active, used_bytes: recordings.reduce((sum, p) => sum + p.recording.bytes, 0) };
  for (const listener of listeners) listener(status);
  return status;
}

function tick() {
  const a = status.active;
  if (!a || a.paused_by) return;
  set({ ...a, frames: a.frames + 1, captured_ms: a.captured_ms + (a.since_frame_ms === null ? 0 : INTERVAL), since_frame_ms: 0 });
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
  status: () => ({ ...set(status.active) }),
  sources: () => SOURCES,
  start(source: string) {
    const picked = SOURCES.find((s) => s.id === source);
    if (!picked) throw new Error('That screen or window is no longer there. Pick again.');
    const { kind, name, app } = picked;
    clearInterval(timer);
    timer = setInterval(tick, INTERVAL);
    return set({ id: 'sample', surface: { kind, name, app }, started_at: Date.now(), paused_by: null, missing: null, frames: 1, captured_ms: 0, since_frame_ms: 0 });
  },
  pause: () => set(status.active && { ...status.active, paused_by: 'user', since_frame_ms: null }),
  resume: () => set(status.active && { ...status.active, paused_by: null, frames: status.active.frames + 1, since_frame_ms: 0 }),
  stop() {
    clearInterval(timer);
    return set(null);
  },
  dismiss: () => set(status.active),
  list: () => recordings.map((p) => p.recording),
  open(id: string) {
    const found = recordings.find((p) => p.recording.id === id);
    if (!found) throw new Error('That recording no longer exists.');
    return found;
  },
  picture,
  delete(id: string) {
    recordings = recordings.filter((p) => p.recording.id !== id);
    return set(status.active);
  },
  listen(listener: (s: RecordingStatus) => void) {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  }
};

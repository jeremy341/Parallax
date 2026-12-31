/** The recorder of the browser mock (`npm run dev`). It captures nothing: its pictures are drawn here and say so. */
import type { Change, Edited, KeptKind, Mask, Playback, RecorderSettings, Recording, RecordingSource, RecordingStatus, Stretch, TimeRange } from './types';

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
  system: 'windows',
  unavailable: null,
  screens_off: null,
  sealed_away: null,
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

function picture(id: string, n: number, masks: Mask[] = []): Promise<Blob> {
  const canvas = document.createElement('canvas');
  [canvas.width, canvas.height] = [1280, 720];
  const c = canvas.getContext('2d')!;
  c.fillStyle = `hsl(${(n * 7) % 360} 18% 88%)`;
  c.fillRect(0, 0, 1280, 720);
  c.fillStyle = '#17191d';
  c.font = '48px sans-serif';
  c.fillText('Sample picture, nothing was captured', 80, 330);
  c.fillText(`${id}, frame ${n}`, 80, 400);
  c.fillStyle = '#ffffff';
  c.fillRect(900, 40, 340, 110);
  c.fillStyle = '#17191d';
  c.font = '28px sans-serif';
  c.fillText('Sample private message', 920, 105);
  c.fillStyle = '#000000';
  for (const m of masks) c.fillRect(m.x, m.y, m.width, m.height);
  return new Promise((done, failed) => canvas.toBlob((b) => (b ? done(b) : failed(new Error('No picture'))), 'image/jpeg'));
}

/** The rules of src-tauri/src/recorder/edit_review.rs in short, so that the pages can be looked at in a browser. */
const edits = new Map<string, Pick<Edited, 'cuts' | 'masks'>>();
const holds = (r: TimeRange, at: number) => at >= r.start_ms && at < r.end_ms;
const touch = (a: TimeRange, b: TimeRange) => a.start_ms < b.end_ms && b.start_ms < a.end_ms;
const joined = (ranges: TimeRange[]) =>
  ranges
    .toSorted((a, b) => a.start_ms - b.start_ms)
    .reduce<TimeRange[]>((out, r) => {
      const last = out.at(-1);
      if (last && r.start_ms <= last.end_ms) last.end_ms = Math.max(last.end_ms, r.end_ms);
      else out.push({ ...r });
      return out;
    }, []);

function edited(id: string): Edited {
  const play = mockRecorder.open(id);
  const { cuts, masks } = edits.get(id) ?? { cuts: [], masks: [] };
  const base = play.recording.started_at ?? 0;
  const range = (s: Stretch) => ({ start_ms: base + s.from_ms, end_ms: base + s.to_ms });
  const shots = play.frames.map((f) => ({ n: f.n, at_ms: base + f.t_ms }));
  const span = { start_ms: base, end_ms: base + play.recording.length_ms };
  const isCut = (at: number) => cuts.some((c) => holds(c.range, at));
  const steps = shots.slice(1).map((s, i) => ({ start_ms: shots[i].at_ms, end_ms: s.at_ms }));
  const captured = steps.filter((s) => play.stretches.some((c) => c.cover === 'captured' && range(c).start_ms <= s.start_ms && range(c).end_ms >= s.end_ms));
  const stays = (s: TimeRange) => !isCut(s.start_ms) && !isCut(s.end_ms) && !cuts.some((c) => touch(c.range, s));
  const covered = joined(captured.filter(stays));
  const sent = shots.filter((s) => covered.some((c) => s.at_ms >= c.start_ms && s.at_ms <= c.end_ms));
  const deleted = play.stretches.filter((s) => s.cover === 'lost').map(range).filter((r) => cuts.some((c) => touch(c.range, r)));
  const lost = joined([...captured.filter((s) => !stays(s)), ...deleted, ...cuts.map((c) => ({ start_ms: Math.max(c.range.start_ms, base), end_ms: Math.min(c.range.end_ms, span.end_ms) }))]);
  return {
    cuts,
    masks,
    left_out: shots.filter((s) => !sent.includes(s)).map((s) => ({ n: s.n, why: isCut(s.at_ms) ? 'cut' : 'alone' })),
    captured_ms: play.recording.captured_ms,
    cut_pictures: shots.filter((s) => isCut(s.at_ms)).length,
    most_covered: Math.min(99, Math.floor(masks.reduce((sum, m) => sum + (m.width * m.height) / 9216, 0))),
    review: {
      span,
      pictures: sent.map((s) => ({ at_ms: s.at_ms, width: 1280, height: 720 })),
      covered,
      covered_ms: covered.reduce((sum, c) => sum + c.end_ms - c.start_ms, 0),
      cuts: lost,
      masks,
      gaps: play.stretches.filter((s) => s.cover !== 'captured' && !lost.some((c) => touch(c, range(s)))).map((s) => ({ range: range(s), reason: s.cover }))
    }
  };
}

function edit(id: string, change: Change): Edited {
  const { cuts, masks } = edits.get(id) ?? { cuts: [], masks: [] };
  const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
  if (change.do === 'cover') {
    const { range } = change;
    // Whole blocks of 16, as the app does it.
    const [x, y] = [change.x, change.y].map((v) => Math.floor(v / 16) * 16);
    const [width, height] = [change.x + change.width - x, change.y + change.height - y].map((v) => Math.ceil(v / 16) * 16);
    edits.set(id, { cuts, masks: [...masks, { range, x, y, width, height, of_width: 1280, of_height: 720 }] });
  } else if (change.do === 'uncover') edits.set(id, { cuts, masks: masks.filter((m) => !same(m, change.mask)) });
  else {
    const rest = cuts.filter((c) => !same(c.range, change.range));
    edits.set(id, { masks, cuts: change.do === 'cut' ? [...rest, { range: change.range, deleted: false }] : rest });
  }
  return edited(id);
}

function sampleOf(id: string): Playback {
  const found = recordings.find((p) => p.recording.id === id);
  if (!found) throw new Error('That recording no longer exists.');
  return found;
}

export const mockRecorder = {
  edits: edited,
  edit,
  eraseCut(id: string) {
    const { cuts, masks } = edits.get(id) ?? { cuts: [], masks: [] };
    const play = sampleOf(id);
    const base = play.recording.started_at ?? 0;
    const gone = (t: number) => cuts.some((c) => holds(c.range, base + t));
    const { review } = edited(id);
    edits.set(id, { masks, cuts: cuts.map((c) => ({ ...c, deleted: true })) });
    play.frames = play.frames.filter((f) => !gone(f.t_ms));
    play.stretches = [...review.covered.map((r) => ({ range: r, reason: 'captured' as const })), ...review.cuts.map((r) => ({ range: r, reason: 'lost' as const })), ...review.gaps]
      .map((s) => ({ from_ms: s.range.start_ms - base, to_ms: s.range.end_ms - base, cover: s.reason }))
      .sort((a, b) => a.from_ms - b.from_ms);
    play.recording = { ...play.recording, frames: play.frames.length, captured_ms: review.covered_ms, bytes: play.frames.length * 240_000 };
    set({ kept_rev: status.kept_rev + 1 });
    return edited(id);
  },
  reviewPicture(id: string, at_ms: number) {
    const { review, masks } = edited(id);
    if (!review.pictures.some((p) => p.at_ms === at_ms)) throw new Error('A reviewer would not get that picture.');
    return picture('As a reviewer', 1 + review.pictures.findIndex((p) => p.at_ms === at_ms), masks.filter((m) => holds(m.range, at_ms)));
  },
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
    // A copy, like everything that comes from the app: what is on the screen must not change by itself.
    return { ...sampleOf(id) };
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

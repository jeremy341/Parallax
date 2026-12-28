/** Proof requests of the browser mock. Pick one with `?checks=off|none|full|gaps|sending|sent|fine|mismatch|missed`.
 *  Nothing is sent: it only draws the states. */
import { mockRecorder } from '$lib/recording/mock';
import type { TimeRange } from '$lib/recording/types';
import type { Checks, Prepared, ProofRequest, ProofStatus, Sending } from './types';

const STATES = ['off', 'none', 'full', 'gaps', 'sending', 'sent', 'fine', 'mismatch', 'missed'] as const;
type State = (typeof STATES)[number];
const KEY = 'parallax.mock.checks';
/** The first recording of the recorder mock. Minutes 30 to 40 of it have no gap, the first 30 have two. */
const RECORDING = '20261222-141500';
const MIN = 60_000;

const listeners = new Set<(s: Sending) => void>();
let checks: Checks | null = null;

function request(id: number, from_min: number, to_min: number, status: ProofStatus, more: Partial<ProofRequest> = {}): ProofRequest {
  const base = mockRecorder.open(RECORDING).recording.started_at ?? 0;
  return {
    id,
    why: 'a random check',
    start_ms: base + from_min * MIN,
    end_ms: base + to_min * MIN,
    due_ms: base + to_min * MIN + 7 * 24 * 60 * MIN,
    status,
    note: null,
    pictures: 0,
    ...more
  };
}

function start(): Checks {
  const q = new URLSearchParams(window.location.search).get('checks') ?? sessionStorage.getItem(KEY);
  const name: State = STATES.find((s) => s === q) ?? 'off';
  sessionStorage.setItem(KEY, name);
  const full = () => request(5, 30, 40, 'open', { why: 'input in nearly every second for 20 minutes or more' });
  const requests: Record<State, ProofRequest[]> = {
    off: [],
    none: [],
    full: [full()],
    gaps: [request(4, 0, 30, 'open')],
    sending: [full()],
    sent: [request(5, 30, 40, 'sent', { pictures: 61 })],
    fine: [request(3, -180, -150, 'ok', { pictures: 174 })],
    mismatch: [request(2, -1500, -1470, 'not_ok', { pictures: 180, why: 'time counted on two computers at once', note: 'The pictures show one screen that does not change.' })],
    missed: [request(1, -11520, -11490, 'missed'), request(0, -13000, -12970, 'not_reviewed', { pictures: 90 })]
  };
  const sending = name === 'sending' ? { id: 5, sent: 23, total: 61, done: false, error: null } : null;
  return { state: 'ok', on: name !== 'off', requests: requests[name], sending };
}

const now = () => (checks ??= start());
const copy = (): Checks => structuredClone(now());
const overlap = (a: TimeRange, b: TimeRange) => Math.max(0, Math.min(a.end_ms, b.end_ms) - Math.max(a.start_ms, b.start_ms));

function find(id: number): ProofRequest {
  const found = now().requests.find((r) => r.id === id);
  if (!found) throw new Error('This request is not there any more.');
  return found;
}

function change(id: number, status: ProofStatus, pictures: number): Checks {
  checks = { ...now(), requests: now().requests.map((r) => (r.id === id ? { ...r, status, pictures } : r)) };
  return copy();
}

function prepare(id: number): Prepared {
  const r = find(id);
  const window = { start_ms: r.start_ms, end_ms: r.end_ms };
  const play = mockRecorder.open(RECORDING);
  const base = play.recording.started_at ?? 0;
  const { review, left_out, masks } = mockRecorder.edits(RECORDING);
  const shots = play.frames.filter((f) => base + f.t_ms >= r.start_ms && base + f.t_ms <= r.end_ms);
  const pictures = shots.filter((f) => !left_out.some((l) => l.n === f.n)).map((f) => base + f.t_ms);
  const sum = (ranges: TimeRange[]) => ranges.reduce((total, x) => total + overlap(x, window), 0);
  const covered_ms = sum(review.covered);
  const recorded = sum(play.stretches.filter((s) => s.cover === 'captured').map((s) => ({ start_ms: base + s.from_ms, end_ms: base + s.to_ms })));
  return {
    id,
    version: JSON.stringify([pictures, masks]),
    pictures,
    covered_ms,
    cut_ms: recorded - covered_ms,
    missing_ms: r.end_ms - r.start_ms - recorded,
    recordings: shots.length ? [{ id: RECORDING, name: play.recording.surface?.name ?? 'Unknown', range: { start_ms: base + shots[0].t_ms, end_ms: base + shots[shots.length - 1].t_ms + 1 } }] : [],
    unreadable: 0
  };
}

export const mockProof = {
  list: copy,
  set(on: boolean) {
    checks = { ...now(), on };
    return copy();
  },
  prepare,
  picture: (id: number, at_ms: number) => {
    find(id);
    return mockRecorder.reviewPicture(RECORDING, at_ms);
  },
  send(id: number): Sending {
    const total = prepare(id).pictures.length;
    let sending: Sending = { id, sent: 0, total, done: false, error: null };
    checks = { ...now(), sending };
    const timer = setInterval(() => {
      const sent = Math.min(total, sending.sent + Math.ceil(total / 12));
      sending = { ...sending, sent, done: sent === total };
      if (sending.done) {
        clearInterval(timer);
        change(id, 'sent', total);
      }
      checks = { ...now(), sending };
      for (const listener of listeners) listener(sending);
    }, 250);
    return sending;
  },
  withdraw(id: number) {
    checks = { ...now(), sending: null };
    return change(id, 'open', 0);
  },
  listen(listener: (s: Sending) => void) {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  }
};

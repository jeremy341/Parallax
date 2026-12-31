// How long a diff was looked at and how many of its changed lines came on screen. The two sides are compared here, in
// memory, and only the two numbers leave.

export interface Hunk {
  /** First line of the change on the changed side (0-based). */
  at: number;
  added: number;
  removed: number;
}

/** Sides longer than this, or further apart than this many lines, are not compared. */
const MAX_LINES = 50_000;
const MAX_EDITS = 2000;
/** A gap with nothing moving counts as this much at most. */
export const MAX_GAP_MS = 60_000;
const MIN_SECS = 5;
/** A diff scrolls itself to its first change as it opens. */
const SETTLE_MS = 1500;

/** The changed runs between two texts, by lines (Myers). Undefined when they are too big or too different to compare. */
export function hunks(before: readonly string[], after: readonly string[]): Hunk[] | undefined {
  let start = 0;
  while (start < before.length && start < after.length && before[start] === after[start]) start++;
  let endA = before.length;
  let endB = after.length;
  while (endA > start && endB > start && before[endA - 1] === after[endB - 1]) (endA--, endB--);
  const a = before.slice(start, endA);
  const b = after.slice(start, endB);
  if (a.length === 0 && b.length === 0) return [];
  if (a.length > MAX_LINES || b.length > MAX_LINES) return undefined;
  if (a.length === 0 || b.length === 0) return [{ at: start, added: b.length, removed: a.length }];

  const max = Math.min(a.length + b.length, MAX_EDITS);
  const v = new Int32Array(2 * max + 2);
  const trace: Int32Array[] = [];
  let found = -1;
  for (let d = 0; d <= max && found < 0; d++) {
    for (let k = -d; k <= d; k += 2) {
      let x = k === -d || (k !== d && v[max + k - 1] < v[max + k + 1]) ? v[max + k + 1] : v[max + k - 1] + 1;
      let y = x - k;
      while (x < a.length && y < b.length && a[x] === b[y]) (x++, y++);
      v[max + k] = x;
      if (x >= a.length && y >= b.length) {
        found = d;
        break;
      }
    }
    trace.push(v.slice(max - d, max + d + 1));
  }
  if (found < 0) return undefined;

  // Walk back, collecting each single edit, then join the ones that touch.
  const edits: { x: number; y: number; insert: boolean }[] = [];
  let x = a.length;
  let y = b.length;
  for (let d = found; d > 0; d--) {
    const prev = trace[d - 1];
    const get = (k: number) => prev[k + d - 1];
    const k = x - y;
    const down = k === -d || (k !== d && get(k - 1) < get(k + 1));
    const px = get(down ? k + 1 : k - 1);
    const py = px - (down ? k + 1 : k - 1);
    edits.push({ x: px, y: py, insert: down });
    x = px;
    y = py;
  }
  const out: Hunk[] = [];
  let nextX = -1;
  let nextY = -1;
  for (const e of edits.reverse()) {
    if (e.x !== nextX || e.y !== nextY) out.push({ at: start + e.y, added: 0, removed: 0 });
    const hunk = out[out.length - 1];
    if (e.insert) hunk.added++;
    else hunk.removed++;
    nextX = e.x + (e.insert ? 0 : 1);
    nextY = e.y + (e.insert ? 1 : 0);
  }
  return out;
}

/** One stretch of a diff in front, from when it came there until it left. */
export class Stretch {
  private last: number;
  private ms = 0;
  private moved = false;
  private opened: number;
  private ranges: [number, number][] = [];

  constructor(now: number) {
    this.opened = this.last = now;
  }

  private pass(now: number): void {
    this.ms += Math.min(Math.max(0, now - this.last), MAX_GAP_MS);
    this.last = now;
  }

  /** The changed side shows these lines, first and last included. */
  show(ranges: readonly (readonly [number, number])[]): void {
    for (const [from, to] of ranges) {
      if (!this.ranges.some(([f, t]) => f === from && t === to)) this.ranges.push([from, to]);
    }
  }

  /** The person scrolled or selected. */
  move(now: number): void {
    if (now - this.opened < SETTLE_MS) return;
    this.pass(now);
    this.moved = true;
  }

  /** What to report, if it was more than a glance at something that stayed still. */
  end(now: number, changes: readonly Hunk[]): { seconds: number; lines: number } | undefined {
    this.pass(now);
    const seconds = Math.round(this.ms / 1000);
    if (!this.moved || seconds < MIN_SECS) return undefined;
    const shown = (line: number) => this.ranges.some(([from, to]) => line >= from && line <= to);
    let lines = 0;
    for (const h of changes) {
      for (let line = h.at; line < h.at + h.added; line++) if (shown(line)) lines++;
      // Removed lines sit between lines of the changed side.
      if (h.removed && (shown(h.at) || shown(h.at - 1))) lines += h.removed;
    }
    return { seconds, lines };
  }
}

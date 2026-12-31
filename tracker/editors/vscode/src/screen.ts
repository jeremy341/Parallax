// Which parts of the file in front are on screen, as numbers: a block of 10 lines by its place in the file, and how
// many words it holds. The words are counted here; no text leaves. See tracker/docs/screen-reading.md.

export const BLOCK_LINES = 10;
export const MAX_BLOCKS = 64;
export const MAX_WORDS = 400;
export const QUIET_MS = 1000;
/** Changed blocks go at most this often: parallaxd takes a flood as nothing on screen. */
export const GAP_MS = 2000;
/** A line longer than this, as in a minified file, is counted up to here. */
const MAX_LINE = 4000;

export interface Block { at: number; words: number }

/** What `POST /v1/evidence` takes. No file means no text of this window is in front. */
export interface TextReport {
  event: 'text';
  editor: string;
  folder: string | null;
  file: string | null;
  blocks: Block[];
}

/** A word is a run of letters, digits and underscores; punctuation and symbols split them. `a.b_c(1)` is three. */
export function wordsIn(text: string): number {
  return text.slice(0, MAX_LINE).match(/[\p{L}\p{M}\p{N}_]+(?:['’][\p{L}\p{M}\p{N}_]+)*/gu)?.length ?? 0;
}

/**
 * The blocks on screen: at least half of the block's own lines are visible. `ranges` are first and last visible line, so
 * folded lines are in none. A block holding a line `left` names is left out whole, as is one without words.
 */
export function blocksOnScreen(
  lineCount: number,
  ranges: readonly (readonly [number, number])[],
  text: (line: number) => string,
  left: (line: number) => boolean,
): Block[] {
  const visible = new Set<number>();
  for (const [from, to] of ranges) {
    for (let line = Math.max(0, from); line <= Math.min(to, lineCount - 1); line++) visible.add(line);
  }
  const seen = new Map<number, number>();
  for (const line of visible) seen.set(Math.floor(line / BLOCK_LINES), (seen.get(Math.floor(line / BLOCK_LINES)) ?? 0) + 1);
  const out: Block[] = [];
  for (const [at, count] of [...seen].sort((a, b) => a[0] - b[0])) {
    const start = at * BLOCK_LINES;
    const end = Math.min(start + BLOCK_LINES, lineCount);
    if (count * 2 < end - start) continue;
    let words = 0;
    let skip = false;
    for (let line = start; line < end && !skip; line++) {
      skip = left(line);
      if (words < MAX_WORDS) words += wordsIn(text(line));
    }
    if (skip || words === 0) continue;
    out.push({ at, words: Math.min(words, MAX_WORDS) });
    if (out.length === MAX_BLOCKS) break;
  }
  return out;
}

/** Sends what is on screen when it changes, after a quiet moment, one report at a time and in order. */
export class Reporter {
  /** What was last sent. Undefined before anything was; empty after a send that failed. */
  private last: string | undefined;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private queue: Promise<unknown> = Promise.resolve();
  /** When blocks were last sent. */
  private sentAt = -Infinity;

  constructor(
    private look: () => TextReport,
    private send: (report: TextReport) => Promise<boolean>,
  ) {}

  /** Something moved: look once it has been still for a moment. */
  soon(): void {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.now(), QUIET_MS);
  }

  /** Look and report at once, as when the window is left. */
  now(): void {
    clearTimeout(this.timer);
    this.report(this.look());
  }

  /** parallaxd forgets the text on a pause or a flood, so what is on screen is said again now and then. */
  again(): void {
    const report = this.look();
    if (report.blocks.length === 0) return;
    this.last = '';
    this.report(report);
  }

  /** Nothing is in front any more: the plugin is stopping. */
  stop(): Promise<unknown> {
    clearTimeout(this.timer);
    const report = this.look();
    this.report({ ...report, folder: null, file: null, blocks: [] });
    return this.queue;
  }

  private report(report: TextReport): void {
    const said = JSON.stringify(report);
    // A window that never said it shows text has nothing to take back.
    if (said === this.last || (this.last === undefined && report.file === null)) return;
    if (report.blocks.length) {
      const wait = this.sentAt + GAP_MS - Date.now();
      if (wait > 0) {
        clearTimeout(this.timer);
        this.timer = setTimeout(() => this.now(), wait);
        return;
      }
      this.sentAt = Date.now();
    }
    this.last = said;
    this.queue = this.queue.then(async () => {
      if (!(await this.send(report).catch(() => false)) && this.last === said) this.last = '';
    });
  }
}

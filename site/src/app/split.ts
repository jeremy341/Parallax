// The one split every page draws: counted time in four parts, plus "Other" for kinds the current rule no longer
// writes. It only regroups what the server counted. Nothing here adds agent runtime, and the parts of a split always
// add up to the counted seconds that went in.
import { mergePeriods } from "./activity.ts";
import type { Entry, Period, TodaySpan } from "./types";

export const GROUPS = [
  { id: "edit", label: "Editing", colour: "var(--edit)", classes: ["editing"] },
  { id: "talk", label: "Prompting, reading", colour: "var(--talk)", classes: ["typing", "reading"] },
  { id: "term", label: "Terminal, testing", colour: "var(--term)", classes: ["terminal", "testing"] },
  { id: "gap", label: "Short gaps", colour: "var(--gap)", classes: ["bridge", "trip"] },
  // Observed interaction and documentation (older rule), unclassified time, and kinds a newer server may add.
  { id: "other", label: "Other", colour: "var(--other)", classes: ["interaction", "docs", "other"] },
] as const;

export type GroupId = (typeof GROUPS)[number]["id"];
export type Split = Record<GroupId, number>;

export const groupOf = (kind: string): GroupId => GROUPS.find((g) => (g.classes as readonly string[]).includes(kind))?.id ?? "other";
export const groupInfo = (id: GroupId) => GROUPS.find((g) => g.id === id)!;

export const emptySplit = (): Split => ({ edit: 0, talk: 0, term: 0, gap: 0, other: 0 });
export const splitSum = (split: Split) => GROUPS.reduce((sum, g) => sum + split[g.id], 0);

export function splitOf(rows: readonly { kind: string; seconds: number }[]): Split {
  const out = emptySplit();
  for (const row of rows) if (row.seconds > 0) out[groupOf(row.kind)] += row.seconds;
  return out;
}

/** The parts to print: the four named ones always, "Other" only when there is some. */
export const splitParts = (split: Split) =>
  GROUPS.map((g) => ({ id: g.id, label: g.label, colour: g.colour, seconds: split[g.id] })).filter((p) => p.id !== "other" || p.seconds > 0);

/** The dominant group of a split. */
export const mainGroup = (split: Split): GroupId => GROUPS.reduce<GroupId>((best, g) => (split[g.id] > split[best] ? g.id : best), "edit");

/** A split is only drawn for a total it accounts for: within a minute or two percent. Otherwise the caller draws the
 * total as one bar rather than inventing where the difference went. */
export const accountsFor = (split: Split, total: number) => Math.abs(splitSum(split) - total) <= Math.max(60, total * 0.02);

/** Counted time by project and group, from history entries on the given days. */
export function projectSplits(history: readonly Entry[], dates?: ReadonlySet<string>): Map<string, Split> {
  const out = new Map<string, Split>();
  for (const entry of history) {
    if (entry.counted_s <= 0 || (dates && !dates.has(entry.date))) continue;
    let split = out.get(entry.project);
    if (!split) out.set(entry.project, (split = emptySplit()));
    split[groupOf(entry.kind)] += entry.counted_s;
  }
  return out;
}

export interface Block extends Period {
  /** Counted seconds inside start..end; less than the range when the block spans short uncounted breaks. */
  seconds: number;
  split: Split;
}

const HOUR = 3600;

function clean(spans: readonly TodaySpan[], hours: number) {
  return spans
    .filter((s) => Number.isFinite(s.start_h) && Number.isFinite(s.end_h))
    .map((s) => ({ ...s, start_h: Math.max(0, s.start_h), end_h: Math.min(hours, s.end_h) }))
    .filter((s) => s.end_h > s.start_h)
    .sort((a, b) => a.start_h - b.start_h || a.end_h - b.end_h);
}

function join(a: Block, b: Block): Block {
  const split = emptySplit();
  for (const g of GROUPS) split[g.id] = a.split[g.id] + b.split[g.id];
  return { start_h: a.start_h, end_h: Math.max(a.end_h, b.end_h), seconds: a.seconds + b.seconds, split };
}

/** Counted work in stretches: a break of more than `maxGap` hours starts a new one. */
function chunks(spans: readonly TodaySpan[], hours: number, maxGap: number): Block[][] {
  const out: Block[][] = [];
  let end = -Infinity;
  for (const span of clean(spans, hours)) {
    // Spans from two devices can overlap; only the part not already covered counts.
    const seconds = Math.max(0, span.end_h - Math.max(span.start_h, end)) * HOUR;
    if (span.start_h - end > maxGap) out.push([]);
    const split = emptySplit();
    split[groupOf(span.class)] = seconds;
    out[out.length - 1].push({ start_h: span.start_h, end_h: span.end_h, seconds, split });
    end = Math.max(end, span.end_h);
  }
  return out;
}

export const STRETCH_BREAK = 5 / 60;

export const countedStretches = (spans: readonly TodaySpan[], hours: number): Block[] =>
  chunks(spans, hours, STRETCH_BREAK).map((chunk) => chunk.reduce(join));

/** The blocks of the day strip: one colour each, by what most of the block was. Pieces shorter than `shortest` hours
 * join a neighbour they touch, so a minute of reading inside an hour of editing does not become a sliver. */
export function dayBlocks(spans: readonly TodaySpan[], hours: number, shortest = 4 / 60): Block[] {
  const sameGroup = (list: Block[]) =>
    list.reduce<Block[]>((out, block) => {
      const last = out[out.length - 1];
      if (last && mainGroup(last.split) === mainGroup(block.split)) out[out.length - 1] = join(last, block);
      else out.push(block);
      return out;
    }, []);
  return chunks(spans, hours, 1 / 60).flatMap((chunk) => {
    let list = sameGroup(chunk);
    while (list.length > 1) {
      const length = (b: Block) => b.end_h - b.start_h;
      const at = list.reduce((best, b, i) => (length(b) < length(list[best]) ? i : best), 0);
      if (length(list[at]) >= shortest) break;
      const into = at === 0 ? 1 : at === list.length - 1 ? at - 1 : length(list[at - 1]) >= length(list[at + 1]) ? at - 1 : at + 1;
      const first = Math.min(at, into);
      list.splice(first, 2, join(list[first], list[first + 1]));
      list = sameGroup(list);
    }
    return list;
  });
}

/** When an agent ran and nothing was counted for you. Pieces under a minute are too small to draw or list. */
export function agentAlone(agent: readonly Period[], spans: readonly TodaySpan[], hours: number): Period[] {
  const counted = mergePeriods(spans, 0, hours);
  const out: Period[] = [];
  for (const run of mergePeriods(agent, 0, hours)) {
    let at = run.start_h;
    for (const c of counted) {
      if (c.end_h <= at || c.start_h >= run.end_h) continue;
      if (c.start_h > at) out.push({ start_h: at, end_h: c.start_h });
      at = Math.max(at, c.end_h);
    }
    if (at < run.end_h) out.push({ start_h: at, end_h: run.end_h });
  }
  return out.filter((p) => p.end_h - p.start_h >= 1 / 60);
}

/** The whole hours the strip shows: around everything on it, at least four hours wide. */
export function stripDomain(periods: readonly Period[], hours: number): [number, number] {
  if (!periods.length) return [0, hours];
  let lo = Math.floor(Math.min(...periods.map((p) => p.start_h)));
  let hi = Math.ceil(Math.max(...periods.map((p) => p.end_h)));
  while (hi - lo < 4 && (lo > 0 || hi < hours)) {
    if (hi < hours) hi = Math.min(hours, hi + 1);
    if (hi - lo < 4 && lo > 0) lo -= 1;
  }
  return [Math.max(0, lo), Math.min(hours, hi)];
}

/** Axis labels on whole hours, at most seven of them, always with both ends. */
export function stripTicks(lo: number, hi: number): number[] {
  const step = [1, 2, 3, 4, 6].find((s) => (hi - lo) / s <= 5) ?? 6;
  const ticks = [lo];
  for (let t = lo + step; t <= hi - step * 0.6; t += step) ticks.push(t);
  ticks.push(hi);
  return ticks;
}

// The one split every page draws: counted time in five parts, plus "Other" for the kinds outside them. It
// only regroups what the server counted. Nothing here adds agent runtime, and the parts of a split always
// add up to the counted seconds that went in.
import { mergePeriods } from "./activity.ts";
import type { Entry, TodaySpan } from "./types";

export const GROUPS = [
  { id: "edit", label: "Editing", colour: "var(--edit)", classes: ["editing"] },
  { id: "write", label: "Writing prompts", colour: "var(--write)", classes: ["typing", "interaction"] },
  { id: "read", label: "Reading replies", colour: "var(--read)", classes: ["reading", "docs"] },
  { id: "term", label: "Terminal, testing", colour: "var(--term)", classes: ["terminal", "testing"] },
  { id: "gap", label: "Short gaps", colour: "var(--gap)", classes: ["bridge", "trip"] },
  // Unclassified time, and kinds a newer server may add.
  { id: "other", label: "Other", colour: "var(--other)", classes: ["other"] },
] as const;

export type GroupId = (typeof GROUPS)[number]["id"];
export type Split = Record<GroupId, number>;

export const groupOf = (kind: string): GroupId => GROUPS.find((g) => (g.classes as readonly string[]).includes(kind))?.id ?? "other";
export const groupInfo = (id: GroupId) => GROUPS.find((g) => g.id === id)!;

export const emptySplit = (): Split => ({ edit: 0, write: 0, read: 0, term: 0, gap: 0, other: 0 });
export const splitSum = (split: Split) => GROUPS.reduce((sum, g) => sum + split[g.id], 0);

export function splitOf(rows: readonly { kind: string; seconds: number }[]): Split {
  const out = emptySplit();
  for (const row of rows) if (row.seconds > 0) out[groupOf(row.kind)] += row.seconds;
  return out;
}

/** The parts to print: the five named ones always, "Other" only when there is some. */
export const splitParts = (split: Split) =>
  GROUPS.map((g) => ({ id: g.id, label: g.label, colour: g.colour, seconds: split[g.id] })).filter((p) => p.id !== "other" || p.seconds > 0);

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

/** The day graph: counted seconds in each hour. Overlaps between devices count once, and an interval that crosses an
 * hour is split at it, so the columns add up to the counted time. They run from the first counted hour to the last, at
 * least six of them, padded backwards so that none stands for an hour that hasn't happened yet. */
export function hourly(spans: readonly TodaySpan[], hours: number): { lo: number; seconds: number[] } {
  const counted = mergePeriods(spans, 0, hours);
  if (!counted.length) return { lo: 0, seconds: [] };
  const last = Math.ceil(Math.max(...counted.map((p) => p.end_h)));
  const lo = Math.max(0, Math.min(Math.floor(counted[0].start_h), last - 6));
  const seconds = Array.from({ length: Math.max(last, lo + 6) - lo }, (_, i) =>
    Math.round(counted.reduce((sum, p) => sum + Math.max(0, Math.min(p.end_h, lo + i + 1) - Math.max(p.start_h, lo + i)) * 3600, 0)));
  return { lo, seconds };
}

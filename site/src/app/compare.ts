// The chosen range beside the period just before it, by the desktop app's rules (apps/desktop/src/lib/data/trends.ts).
import { addDays, fromIso, iso } from "./analytics.ts";
import type { Entry } from "./types";

/** The first date anything was recorded. Days before it are unknown, not days with nothing counted. */
export function historyStart(history: readonly Entry[]): string | undefined {
  let first: string | undefined;
  for (const e of history) if ((e.counted_s > 0 || e.agent_s > 0) && (first === undefined || e.date < first)) first = e.date;
  return first;
}

export interface Periods {
  current: string[];
  previous: string[];
  /** Only the last 7 days of the range are compared, because the history doesn't reach back a whole range. */
  lastWeek: boolean;
}

/**
 * Two periods of the same length: the range and the one just before it, or else the range's last 7 days and the 7
 * before. undefined when the history doesn't cover the earlier one. `dates` are consecutive.
 */
export function periodsOf(dates: readonly string[], since: string | undefined): Periods | undefined {
  if (!dates.length || since === undefined) return undefined;
  const before = (list: readonly string[]) => list.map((d) => iso(addDays(fromIso(d), -list.length)));
  const whole = before(dates);
  if (whole[0] >= since) return { current: [...dates], previous: whole, lastWeek: false };
  if (dates.length <= 7) return undefined;
  const current = dates.slice(-7);
  const previous = before(current);
  return previous[0] >= since ? { current, previous, lastWeek: true } : undefined;
}

export interface Change {
  name: string;
  now: number;
  before: number;
}

/** Each project's counted time in the two periods, the ones with most time in either first. */
export function changes(entries: readonly Entry[], periods: Periods, top: number): { rows: Change[]; now: number; before: number; more: number } {
  const current = new Set(periods.current);
  const previous = new Set(periods.previous);
  const map = new Map<string, Change>();
  let now = 0;
  let before = 0;
  for (const e of entries) {
    const which = current.has(e.date) ? "now" : previous.has(e.date) ? "before" : undefined;
    if (!which || e.counted_s <= 0) continue;
    if (which === "now") now += e.counted_s;
    else before += e.counted_s;
    let row = map.get(e.project);
    if (!row) map.set(e.project, (row = { name: e.project, now: 0, before: 0 }));
    row[which] += e.counted_s;
  }
  const rows = [...map.values()].sort((a, b) => Math.max(b.now, b.before) - Math.max(a.now, a.before) || a.name.localeCompare(b.name));
  return { rows: rows.slice(0, top), now, before, more: Math.max(0, rows.length - top) };
}

/** The difference between two figures as both are shown, in whole minutes: positive when `now` is more. */
export const minuteChange = (now: number, before: number) => (Math.floor(now / 60) - Math.floor(before / 60)) * 60;

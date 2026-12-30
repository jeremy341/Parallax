// The Projects list's rules: what a row is, how the name filter works, the sort orders and the last twelve weeks.
import { shiftIso, weekStart } from '$lib/data/analytics';
import { projectName } from '$lib/data/format';
import type { Split } from '$lib/data/split';
import type { Entry } from '$lib/data/types';

export interface ProjectRow {
  /** The project id. "" is the time with no project. */
  name: string;
  counted_s: number;
  /** undefined: the server did not report agent runtime for this project. */
  agent_s: number | undefined;
  /** "" when no editor reported a language. */
  language: string;
  /** The app or editor most of it was in. Left out when none was reported. */
  app?: string;
  archived: boolean;
  /** Left out when it does not account for the counted total: the bar is then one neutral piece. */
  split?: Split;
}

export type ProjectSort = 'recent' | 'counted' | 'agent' | 'name';

export const SORT_OPTIONS: { value: ProjectSort; label: string }[] = [
  { value: 'recent', label: 'Recent' },
  { value: 'counted', label: 'Most time' },
  { value: 'agent', label: 'Agent ran' },
  { value: 'name', label: 'A to Z' }
];

export const WEEKS = 12;

export interface Activity {
  /** Counted seconds per week, oldest first; the last one is this week. */
  weeks: number[];
  /** The last date with counted time. */
  last: string;
}

/** Counted time per week for the last twelve weeks, and the last day with any, from all of the history. */
export function activity(history: readonly Entry[], today: string): Map<string, Activity> {
  const starts = Array.from({ length: WEEKS }, (_, i) => weekStart(shiftIso(today, -7 * (WEEKS - 1 - i))));
  const out = new Map<string, Activity>();
  for (const e of history) {
    if (e.counted_s <= 0) continue;
    let item = out.get(e.project);
    if (!item) out.set(e.project, (item = { weeks: Array.from({ length: WEEKS }, () => 0), last: e.date }));
    if (e.date > item.last) item.last = e.date;
    const week = starts.indexOf(weekStart(e.date));
    if (week >= 0) item.weeks[week] += e.counted_s;
  }
  return out;
}

/** The search box matches the project name only (what the page labels, "No project" for the unnamed row). */
export function matchesName(row: ProjectRow, query: string): boolean {
  const needle = query.trim().toLowerCase();
  return needle === '' || projectName(row.name).toLowerCase().includes(needle);
}

export function sortRows(rows: ProjectRow[], sort: ProjectSort, known: ReadonlyMap<string, Activity> = new Map()): ProjectRow[] {
  const byName = (a: ProjectRow, b: ProjectRow) => projectName(a.name).localeCompare(projectName(b.name));
  const last = (r: ProjectRow) => known.get(r.name)?.last ?? '';
  return [...rows].sort((a, b) => {
    if (sort === 'name') return byName(a, b);
    if (sort === 'agent') return (b.agent_s ?? -1) - (a.agent_s ?? -1) || byName(a, b);
    if (sort === 'recent') return last(b).localeCompare(last(a)) || b.counted_s - a.counted_s || byName(a, b);
    return b.counted_s - a.counted_s || byName(a, b);
  });
}

/** By when a project was last active. Groups with nothing in them are left out. */
export function byRecency(rows: ProjectRow[], known: ReadonlyMap<string, Activity>, today: string): [string, ProjectRow[]][] {
  const week = shiftIso(today, -6);
  const month = shiftIso(today, -29);
  const last = (r: ProjectRow) => known.get(r.name)?.last ?? '';
  const groups: [string, ProjectRow[]][] = [
    ['Last 7 days', rows.filter((r) => last(r) >= week)],
    ['Last 30 days', rows.filter((r) => last(r) < week && last(r) >= month)],
    ['Earlier', rows.filter((r) => last(r) < month)]
  ];
  return groups.filter(([, list]) => list.length);
}

/** Marks each row archived or not, from the project settings. */
export function withArchived(rows: ProjectRow[], archivedNames: ReadonlySet<string>): ProjectRow[] {
  return rows.map((r) => ({ ...r, archived: archivedNames.has(r.name) }));
}

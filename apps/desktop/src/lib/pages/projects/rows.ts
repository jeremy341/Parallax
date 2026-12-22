// The Projects list's rules: what a row is, how the name filter works, and the two sort orders.
import { projectName } from '$lib/data/format';

export interface ProjectRow {
  /** The project id. "" is the time with no project. */
  name: string;
  counted_s: number;
  /** undefined: the server did not report agent runtime for this project. */
  agent_s: number | undefined;
  /** "" when no editor reported a language. */
  language: string;
  archived: boolean;
}

export type ProjectSort = 'counted' | 'name';

export const SORT_OPTIONS: { value: ProjectSort; label: string }[] = [
  { value: 'counted', label: 'Counted time, most first' },
  { value: 'name', label: 'Name, A to Z' }
];

/** The search box matches the project name only (what the page labels, "No project" for the unnamed row). */
export function matchesName(row: ProjectRow, query: string): boolean {
  const needle = query.trim().toLowerCase();
  return needle === '' || projectName(row.name).toLowerCase().includes(needle);
}

export function sortRows(rows: ProjectRow[], sort: ProjectSort): ProjectRow[] {
  const byName = (a: ProjectRow, b: ProjectRow) => projectName(a.name).localeCompare(projectName(b.name));
  return [...rows].sort((a, b) => (sort === 'name' ? byName(a, b) : b.counted_s - a.counted_s || byName(a, b)));
}

/** Marks each row archived or not, from the project settings. */
export function withArchived(rows: ProjectRow[], archivedNames: ReadonlySet<string>): ProjectRow[] {
  return rows.map((r) => ({ ...r, archived: archivedNames.has(r.name) }));
}

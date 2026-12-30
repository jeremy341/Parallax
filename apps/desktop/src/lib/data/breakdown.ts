// What Languages & Tools, Projects and a project's page draw under their top card: which language went with which app,
// when each project got its time, and one project's share of the history. It only regroups counted time. Nothing here
// reads agent runtime.
import { topAndRest, totalsBy, weekStart, type Total } from './analytics';
import { addsUp } from './today';
import type { Entry } from './types';

/** The id of everything past the largest names. No name starts with a space. */
export const REST = ' rest';

/** The largest total that has a name; time with none is not an answer to "which one". */
export const topNamed = (totals: readonly Total[]) => totals.find((t) => t.name !== '' && t.counted_s > 0);

/** The names a chart shows along one side, with their totals: the largest, time with no name, and the rest together. */
function side(totals: readonly Total[], top: number): { id: string; seconds: number }[] {
	const { shown, rest } = topAndRest(totals, top);
	const out = shown.map((t) => ({ id: t.name, seconds: t.counted_s }));
	return rest > 0 ? [...out, { id: REST, seconds: rest }] : out;
}

export interface Matrix {
	rows: { id: string; seconds: number }[];
	columns: { id: string; seconds: number }[];
	/** Counted seconds, by row and then column. */
	cells: number[][];
	/** The largest cell. */
	most: number;
}

/** Counted time of every app or editor in every language. */
export function appLanguages(entries: Entry[], apps: number, languages: number): Matrix {
	const rows = side(totalsBy(entries, 'editor'), apps);
	const columns = side(totalsBy(entries, 'language'), languages);
	const at = (list: { id: string }[], name: string) => {
		const i = list.findIndex((item) => item.id === name);
		return i < 0 ? list.length - 1 : i;
	};
	const cells = rows.map(() => columns.map(() => 0));
	for (const e of entries) if (e.counted_s > 0) cells[at(rows, e.editor)][at(columns, e.language)] += e.counted_s;
	return { rows, columns, cells, most: Math.max(0, ...cells.flat()) };
}

export interface Lane {
	name: string;
	/** Counted seconds per column. */
	values: number[];
	total: number;
}

export interface Lanes {
	/** A day each, or a Monday-start week: the first date of the range in it, and how many of its days are. */
	columns: { date: string; days: number }[];
	/** Largest total first. */
	lanes: Lane[];
	/** The projects past the ones shown. */
	rest: { projects: number; seconds: number };
	/** The largest single value in the lanes shown. */
	most: number;
}

/** When each project got its time: a lane per project across the dates, which come oldest first. */
export function lanesOf(entries: Entry[], dates: readonly string[], weekly: boolean, top: number): Lanes {
	const columns: Lanes['columns'] = [];
	const columnOf = new Map<string, number>();
	let week = '';
	for (const date of dates) {
		const key = weekly ? weekStart(date) : date;
		if (key !== week) {
			week = key;
			columns.push({ date, days: 0 });
		}
		columns[columns.length - 1].days++;
		columnOf.set(date, columns.length - 1);
	}
	const byName = new Map<string, Lane>();
	for (const e of entries) {
		const column = columnOf.get(e.date);
		if (column === undefined || !(e.counted_s > 0)) continue;
		let lane = byName.get(e.project);
		if (!lane) byName.set(e.project, (lane = { name: e.project, values: columns.map(() => 0), total: 0 }));
		lane.values[column] += e.counted_s;
		lane.total += e.counted_s;
	}
	const all = [...byName.values()].sort((a, b) => b.total - a.total || a.name.localeCompare(b.name));
	// One project left over gets its lane: "1 more project" would take the same room.
	const shown = all.length > top + 1 ? all.slice(0, top) : all;
	const left = all.slice(shown.length);
	return {
		columns,
		lanes: shown,
		rest: { projects: left.length, seconds: left.reduce((n, l) => n + l.total, 0) },
		most: Math.max(0, ...shown.flatMap((l) => l.values))
	};
}

/**
 * One project's history: all of it, and the part on `dates`. undefined when there is none, or when that part doesn't
 * add up to `total`, the figure the project's own page gives for those dates, so that a chart never disagrees with the
 * number above it.
 */
export function projectHistory(history: readonly Entry[], name: string, dates: readonly string[], total: number): { all: Entry[]; recent: Entry[] } | undefined {
	const wanted = new Set(dates);
	const all = history.filter((e) => e.project === name && e.counted_s > 0);
	const recent = all.filter((e) => wanted.has(e.date));
	const sum = recent.reduce((n, e) => n + e.counted_s, 0);
	return all.length > 0 && addsUp(sum, total) ? { all, recent } : undefined;
}

/** The last part of an "owner/repo" name, unless two of the names end alike. */
export function shortNames(names: readonly string[]): string[] {
	const last = (name: string) => name.slice(name.lastIndexOf('/') + 1) || name;
	const seen = new Map<string, number>();
	for (const name of names) seen.set(last(name), (seen.get(last(name)) ?? 0) + 1);
	return names.map((name) => (seen.get(last(name)) === 1 ? last(name) : name));
}

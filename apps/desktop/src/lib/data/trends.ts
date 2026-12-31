// What the Trends page draws under its top card. It only regroups counted time by day, week, kind and project.
// Nothing here adds agent runtime to anything.
import { shiftIso, weekStart, type Series } from './analytics';
import { GROUPS, groupOf } from './split';
import { timeScale } from './today';
import type { Entry } from './types';

/** The first date anything was recorded. Days before it are unknown, not days with nothing counted. */
export function historyStart(history: readonly Entry[] | undefined, agentByDate: Readonly<Record<string, number>> = {}): string | undefined {
	let first: string | undefined;
	for (const e of history ?? []) if ((e.counted_s > 0 || e.agent_s > 0) && (first === undefined || e.date < first)) first = e.date;
	for (const [date, seconds] of Object.entries(agentByDate)) if (seconds > 0 && (first === undefined || date < first)) first = date;
	return first;
}

export interface Periods {
	current: string[];
	previous: string[];
	/** Only the last 7 days of the range are compared, because the history doesn't reach back a whole range. */
	lastWeek: boolean;
}

/**
 * Two periods of the same length to set side by side: the range and the one just before it, or else the range's last 7
 * days and the 7 before. undefined when the history doesn't cover the earlier one. `dates` are consecutive.
 */
export function periodsOf(dates: readonly string[], since: string | undefined): Periods | undefined {
	if (!dates.length || since === undefined) return undefined;
	const before = (list: readonly string[]) => list.map((d) => shiftIso(d, -list.length));
	const whole = before(dates);
	if (whole[0] >= since) return { current: [...dates], previous: whole, lastWeek: false };
	if (dates.length <= 7) return undefined;
	const current = dates.slice(-7);
	const previous = before(current);
	return previous[0] >= since ? { current, previous, lastWeek: true } : undefined;
}

export function runningSum(values: readonly number[]): number[] {
	let sum = 0;
	return values.map((v) => (sum += v));
}

export interface Bucket {
	/** The first chosen date in it. */
	date: string;
	days: number;
}

/** One bucket per date, or per Monday-start week, with the place of every date in them. */
export function bucketsOf(dates: readonly string[], weekly: boolean): { buckets: Bucket[]; at: Map<string, number> } {
	const buckets: Bucket[] = [];
	const at = new Map<string, number>();
	let key = '';
	for (const date of dates) {
		const next = weekly ? weekStart(date) : date;
		if (next !== key) {
			key = next;
			buckets.push({ date, days: 0 });
		}
		buckets[buckets.length - 1].days++;
		at.set(date, buckets.length - 1);
	}
	return { buckets, at };
}

/** Counted time per bucket and kind of activity, the kinds in the order every split is drawn in. */
export function kindStacks(entries: readonly Entry[], dates: readonly string[], weekly: boolean): { series: Series[]; values: number[][] } {
	const { buckets, at } = bucketsOf(dates, weekly);
	const rows = buckets.map(() => GROUPS.map(() => 0));
	for (const e of entries) {
		const i = at.get(e.date);
		if (i !== undefined && e.counted_s > 0) rows[i][GROUPS.findIndex((g) => g.id === groupOf(e.kind))] += e.counted_s;
	}
	const totals = GROUPS.map((_, k) => rows.reduce((sum, row) => sum + row[k], 0));
	const used = GROUPS.map((_, k) => k).filter((k) => totals[k] > 0);
	return {
		series: used.map((k) => ({ key: GROUPS[k].id, label: GROUPS[k].label, colour: GROUPS[k].colour, value: totals[k] })),
		values: rows.map((row) => used.map((k) => row[k]))
	};
}

export interface ProjectSeries {
	name: string;
	total: number;
	/** Counted seconds per bucket. */
	values: number[];
}

/** The biggest projects, each with its own counted time per bucket. `more` is how many are left out. */
export function projectSeries(entries: readonly Entry[], dates: readonly string[], weekly: boolean, top: number): { buckets: Bucket[]; rows: ProjectSeries[]; more: number } {
	const { buckets, at } = bucketsOf(dates, weekly);
	const map = new Map<string, ProjectSeries>();
	for (const e of entries) {
		const i = at.get(e.date);
		if (i === undefined || e.counted_s <= 0) continue;
		let row = map.get(e.project);
		if (!row) map.set(e.project, (row = { name: e.project, total: 0, values: buckets.map(() => 0) }));
		row.total += e.counted_s;
		row.values[i] += e.counted_s;
	}
	const rows = [...map.values()].sort((a, b) => b.total - a.total || a.name.localeCompare(b.name));
	return { buckets, rows: rows.slice(0, top), more: Math.max(0, rows.length - top) };
}

export interface Change {
	name: string;
	now: number;
	before: number;
}

/** Each project's counted time in the two periods, the ones with most time in either first. */
export function changes(entries: readonly Entry[], periods: Periods, top: number): { rows: Change[]; more: number } {
	const current = new Set(periods.current);
	const previous = new Set(periods.previous);
	const map = new Map<string, Change>();
	for (const e of entries) {
		const which = current.has(e.date) ? 'now' : previous.has(e.date) ? 'before' : undefined;
		if (!which || e.counted_s <= 0) continue;
		let row = map.get(e.project);
		if (!row) map.set(e.project, (row = { name: e.project, now: 0, before: 0 }));
		row[which] += e.counted_s;
	}
	const rows = [...map.values()].sort((a, b) => Math.max(b.now, b.before) - Math.max(a.now, a.before) || a.name.localeCompare(b.name));
	return { rows: rows.slice(0, top), more: Math.max(0, rows.length - top) };
}

/** `timeScale` for totals of any size: its steps stop at six hours, which past a day would crowd the axis. */
export function axisScale(most: number): { top: number; ticks: number[] } {
	if (most <= 24 * 3600) return timeScale(most);
	const hours = most / 3600;
	let unit = 1;
	while (hours / (50 * unit) > 5) unit *= 10;
	const step = [10, 20, 25, 50].map((s) => s * unit).find((s) => hours / s <= 5)!;
	const count = Math.ceil(hours / step);
	return { top: count * step * 3600, ticks: Array.from({ length: count + 1 }, (_, i) => i * step * 3600) };
}

/** The difference between two figures as both are shown, in whole minutes: positive when `now` is more. */
export const minuteChange = (now: number, before: number) => (Math.floor(now / 60) - Math.floor(before / 60)) * 60;

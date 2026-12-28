// Pure functions over history entries: date ranges, filters and totals. Every analytics page goes through these.
// They follow `site/src/app/analytics.ts`, so the app and the website read the same numbers the same way.
import type { DayTotal, Entry } from './types';

export const RANGES = [
	['today', 'Today'],
	['yesterday', 'Yesterday'],
	['week', 'This week'],
	['7', 'Last 7 days'],
	['month', 'This month'],
	['30', 'Last 30 days'],
	['year', 'This year'],
	['365', 'Last 12 months'],
	['custom', 'Custom']
] as const;
export type RangeId = (typeof RANGES)[number][0];
export const DEFAULT_RANGE: RangeId = '30';
export const isRangeId = (v: string | null): v is RangeId => RANGES.some(([id]) => id === v);

export const FILTERS = [
	['project', 'Project', 'No project'],
	['language', 'Language', 'No language reported'],
	['editor', 'App or editor', 'Not known'],
	['os', 'System', 'Unknown system']
] as const;
export type FilterKey = (typeof FILTERS)[number][0];
/** The values chosen per filter. A missing key or an empty list means All; "" is a value of its own. */
export type Filters = Partial<Record<FilterKey, string[]>>;

/** Reads the filters from an address. A key may repeat (project=a&project=b); a single value is one entry. */
export function filtersFrom(params: URLSearchParams): Filters {
	const out: Filters = {};
	for (const [key] of FILTERS) {
		const values = [...new Set(params.getAll(key))];
		if (values.length) out[key] = values;
	}
	return out;
}

/** Writes the filters into an address: one repeated parameter per value, and none for All. */
export function writeFilters(params: URLSearchParams, filters: Filters): void {
	for (const [key] of FILTERS) {
		params.delete(key);
		for (const value of filters[key] ?? []) params.append(key, value);
	}
}

export const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
export const fromIso = (s: string) => {
	const [y, m, d] = s.split('-').map(Number);
	return new Date(y, m - 1, d);
};
export const addDays = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
export const shiftIso = (date: string, n: number) => iso(addDays(fromIso(date), n));
/** 0 = Monday … 6 = Sunday. */
export const weekdayIndex = (date: string) => (fromIso(date).getDay() + 6) % 7;

/** Every date of the range, oldest first. `today` is the user's today. Weeks start on Monday. */
export function datesIn(range: RangeId, today: string, from?: string, to?: string): string[] {
	const end = fromIso(today);
	let first = end;
	let last = end;
	if (range === 'yesterday') first = last = addDays(end, -1);
	else if (range === 'week') first = addDays(end, -((end.getDay() + 6) % 7));
	else if (range === '7') first = addDays(end, -6);
	else if (range === 'month') first = new Date(end.getFullYear(), end.getMonth(), 1);
	else if (range === '30') first = addDays(end, -29);
	else if (range === 'year') first = new Date(end.getFullYear(), 0, 1);
	else if (range === '365') first = addDays(end, -364);
	else if (range === 'custom') {
		first = from ? fromIso(from) : addDays(end, -29);
		last = to ? fromIso(to) : end;
		if (last > end) last = end;
		if (first < addDays(end, -364)) first = addDays(end, -364);
		// From after To selects nothing, as on the website; the filter bar says so.
	}
	const out: string[] = [];
	for (let d = first; d <= last; d = addDays(d, 1)) out.push(iso(d));
	return out;
}

export function applyFilters(entries: Entry[], filters: Filters, dates: string[]): Entry[] {
	const wanted = new Set(dates);
	// Inside one filter the choices are OR, between filters AND. Nothing chosen means All.
	const chosen = FILTERS.flatMap(([key]) => (filters[key]?.length ? [[key, new Set(filters[key])] as const] : []));
	return entries.filter((e) => wanted.has(e.date) && chosen.every(([key, values]) => values.has(e[key])));
}

export interface Total {
	name: string;
	counted_s: number;
	agent_s: number;
}

/** Totals per value of one field, largest counted time first. */
export function totalsBy(entries: Entry[], key: FilterKey | 'kind'): Total[] {
	const map = new Map<string, Total>();
	for (const e of entries) {
		const t = map.get(e[key]) ?? { name: e[key], counted_s: 0, agent_s: 0 };
		t.counted_s += e.counted_s;
		t.agent_s += e.agent_s;
		map.set(e[key], t);
	}
	return [...map.values()].sort((a, b) => b.counted_s - a.counted_s || b.agent_s - a.agent_s || a.name.localeCompare(b.name));
}

/** Adds two "counted while an agent ran" figures. If either is not reported, so is the sum. */
export const addTogether = (a: number | undefined, b: number | undefined) => (a === undefined || b === undefined ? undefined : a + b);

/** One row per date, in the order given; days with nothing are zeros. */
export function perDay(entries: Entry[], dates: string[]): DayTotal[] {
	const map = new Map<string, DayTotal>(dates.map((date) => [date, { date, counted_s: 0, agent_s: 0 }]));
	for (const e of entries) {
		const row = map.get(e.date);
		if (row) {
			row.counted_s += e.counted_s;
			row.agent_s += e.agent_s;
		}
	}
	return [...map.values()];
}

export const sumTotals = (list: { counted_s: number; agent_s: number }[]) =>
	list.reduce((sum, e) => ({ counted_s: sum.counted_s + e.counted_s, agent_s: sum.agent_s + e.agent_s }), { counted_s: 0, agent_s: 0 });

/** Counted seconds per date. */
export function countedByDate(entries: Entry[]): Map<string, number> {
	const out = new Map<string, number>();
	for (const e of entries) out.set(e.date, (out.get(e.date) ?? 0) + e.counted_s);
	return out;
}

/** One row per Monday-start week. `days` is how many of the given days it holds; `date` is the first of them. */
export function byWeek(days: DayTotal[]): (DayTotal & { days: number })[] {
	const out: (DayTotal & { days: number })[] = [];
	let monday = '';
	for (const d of days) {
		if (weekStart(d.date) !== monday) {
			monday = weekStart(d.date);
			out.push({ date: d.date, counted_s: 0, agent_s: 0, days: 0 });
		}
		const week = out[out.length - 1];
		week.counted_s += d.counted_s;
		week.agent_s += d.agent_s;
		week.days++;
	}
	return out;
}

/**
 * How the days of a range went, as the website's Habits page reads them. A weekday's average is its counted total
 * divided by how often that weekday occurs in `dates`, so a range with five Mondays does not favour Monday.
 */
export function rhythm(dates: string[], seconds: Map<string, number>) {
	const totals = Array.from({ length: 7 }, () => 0);
	const occurs = Array.from({ length: 7 }, () => 0);
	let total = 0;
	let worked = 0;
	let run = 0;
	let longest = 0;
	for (const date of dates) {
		const s = seconds.get(date) ?? 0;
		totals[weekdayIndex(date)] += s;
		occurs[weekdayIndex(date)]++;
		total += s;
		if (s > 0) worked++;
		run = s > 0 ? run + 1 : 0;
		longest = Math.max(longest, run);
	}
	const averages = totals.map((s, i) => (occurs[i] ? s / occurs[i] : 0));
	const top = Math.max(...averages);
	return {
		total_s: total,
		worked,
		longest,
		worked_average_s: worked ? total / worked : 0,
		/** 0 = Monday. undefined when nothing was counted. */
		busiest: top > 0 ? averages.indexOf(top) : undefined,
		busiest_average_s: top
	};
}

export const OTHER_COLOUR = 'var(--cat-other)'; // "Other" is pale: it is not one thing
export const TOP_SLICES = 5;

/**
 * The names a part-of-whole chart draws, largest first, and the seconds in the rest. Past `top` names the others are
 * added together, unless that would be only one of them. Time with no name keeps its own row.
 */
export function topAndRest(totals: readonly { name: string; counted_s: number }[], top: number) {
	const some = totals.filter((t) => t.counted_s > 0).sort((a, b) => b.counted_s - a.counted_s);
	const named = some.filter((t) => t.name !== '');
	const kept = new Set(named.length > top + 1 ? named.slice(0, top) : named);
	return {
		shown: some.filter((t) => t.name === '' || kept.has(t)),
		rest: named.filter((t) => !kept.has(t)).reduce((n, t) => n + t.counted_s, 0)
	};
}

/** The Monday that starts the week of a date. */
export const weekStart = (date: string) => shiftIso(date, -weekdayIndex(date));

/** One series of a stacked column chart. */
export interface Series {
	key: string;
	label: string;
	colour: string;
	/** The series' total over the whole chart, in the chart's own measure. */
	value: number;
}

/** One column: a day, or the week that starts on `date`. */
export interface Stack {
	date: string;
	/** How many of the column's days are inside the range. */
	days: number;
	values: number[]; // follows the series, in the same order
	total: number;
}

/**
 * Rows of one measure, stacked by name per day or per Monday-start week of the range. The largest names get their own
 * series and the rest share one. undefined when there is nothing to draw, or no row has a name to tell apart.
 */
export function stacksOf(
	rows: readonly { date: string; name: string; value: number }[],
	dates: string[],
	weekly: boolean,
	label: (name: string) => string,
	colour: (name: string) => string
): { series: Series[]; stacks: Stack[] } | undefined {
	const columnOf = (date: string) => (weekly ? weekStart(date) : date);
	const stacks: Stack[] = [];
	const byDate = new Map<string, Stack>();
	for (const date of dates) {
		const key = columnOf(date);
		let stack = byDate.get(key);
		if (!stack) {
			stack = { date: key, days: 0, values: [], total: 0 };
			byDate.set(key, stack);
			stacks.push(stack);
		}
		stack.days++;
	}
	const inRange = rows.filter((r) => r.value > 0 && byDate.has(columnOf(r.date)));
	const totals = new Map<string, number>();
	for (const r of inRange) totals.set(r.name, (totals.get(r.name) ?? 0) + r.value);
	if (![...totals.keys()].some((name) => name !== '')) return undefined;

	const { shown, rest } = topAndRest([...totals].map(([name, value]) => ({ name, counted_s: value })), TOP_SLICES);
	const series: Series[] = shown.map((t) => ({ key: t.name, label: label(t.name), colour: colour(t.name), value: t.counted_s }));
	if (rest > 0) series.push({ key: ' rest', label: 'Other', colour: OTHER_COLOUR, value: rest });
	const slot = new Map(shown.map((t, i) => [t.name, i]));
	for (const stack of stacks) stack.values = series.map(() => 0);
	for (const r of inRange) {
		const stack = byDate.get(columnOf(r.date))!;
		stack.values[slot.get(r.name) ?? series.length - 1] += r.value;
		stack.total += r.value;
	}
	return { series, stacks };
}

/** Counted seconds for each weekday (Monday is row 0) and hour of day (0 to 23), summed over the entries. */
export function weekdayHours(entries: Entry[]): number[][] {
	const grid = Array.from({ length: 7 }, () => Array.from({ length: 24 }, () => 0));
	for (const e of entries) {
		if (e.hour >= 0 && e.hour < 24 && e.counted_s > 0) grid[weekdayIndex(e.date)][e.hour] += e.counted_s;
	}
	return grid;
}

/** The same grid with every `step` hours put together (1 keeps hours, 2 gives twelve columns). `step` divides 24. */
export function mergeHours(grid: number[][], step: number): number[][] {
	return grid.map((row) => Array.from({ length: 24 / step }, (_, c) => row.slice(c * step, c * step + step).reduce((sum, s) => sum + s, 0)));
}

export const USUAL_WEEKS = 8;

/**
 * The usual counted time on this weekday: the average over the previous 8 same weekdays, days with none counted as
 * zero. Only weekdays on or after the earliest history date are used, so a short history is not padded with zeros.
 * `weeks` is how many were used; the average is 0 when none were.
 */
export function usualDay(history: Entry[], today: string): { weeks: number; average_s: number; since: string } {
	let since = '';
	const seconds = new Map<string, number>();
	for (const e of history) {
		if (since === '' || e.date < since) since = e.date;
		seconds.set(e.date, (seconds.get(e.date) ?? 0) + e.counted_s);
	}
	let weeks = 0;
	let sum = 0;
	for (let k = 1; k <= USUAL_WEEKS && since !== ''; k++) {
		const date = shiftIso(today, -7 * k);
		if (date < since) break;
		weeks++;
		sum += seconds.get(date) ?? 0;
	}
	return { weeks, average_s: weeks ? sum / weeks : 0, since };
}

/** Counted seconds in each hour of one day. */
export function hoursOf(history: Entry[], date: string): number[] {
	const hours = Array.from({ length: 24 }, () => 0);
	for (const e of history) if (e.date === date && e.hour >= 0 && e.hour < 24) hours[e.hour] += e.counted_s;
	return hours;
}

/** The same hours averaged over the weekdays `usualDay` uses. undefined when it uses none. */
export function usualHours(history: Entry[], today: string, weeks: number): number[] | undefined {
	if (weeks === 0) return undefined;
	const days = Array.from({ length: weeks }, (_, k) => hoursOf(history, shiftIso(today, -7 * (k + 1))));
	return days[0].map((_, h) => days.reduce((sum, d) => sum + d[h], 0) / weeks);
}

/** A conservative fallback for servers that send daily totals but no hourly history. */
export function usualDayFromDays(days: DayTotal[], today: string): { weeks: number; average_s: number; since: string } {
	const byDate = new Map(days.map((day) => [day.date, day]));
	const since = days.find((day) => day.counted_s > 0 || day.agent_s > 0)?.date ?? today;
	let weeks = 0;
	let sum = 0;
	for (let week = 1; week <= USUAL_WEEKS; week++) {
		const date = shiftIso(today, -7 * week);
		if (date < since) break;
		const day = byDate.get(date);
		if (!day) break;
		weeks++;
		sum += day.counted_s;
	}
	return { weeks, average_s: weeks ? sum / weeks : 0, since };
}

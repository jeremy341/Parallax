// What the Habits page draws: counted time by date and hour, by part of the day and by weekday, and how long the days
// were. Counted time only.
import { weekdayIndex } from './analytics';
import type { Entry } from './types';

/** Counted seconds for every chosen date (a row each) and hour of the day. */
export function dayHours(entries: readonly Entry[], dates: readonly string[]): number[][] {
	const grid = dates.map(() => Array.from({ length: 24 }, () => 0));
	const at = new Map(dates.map((date, i) => [date, i]));
	for (const e of entries) {
		const i = at.get(e.date);
		if (i !== undefined && e.hour >= 0 && e.hour < 24 && e.counted_s > 0) grid[i][e.hour] += e.counted_s;
	}
	return grid;
}

export const hourTotals = (grid: readonly (readonly number[])[]): number[] => Array.from({ length: 24 }, (_, h) => grid.reduce((sum, day) => sum + day[h], 0));

export const BANDS = [
	{ id: 'night', label: 'Night', from: 0, to: 6 },
	{ id: 'morning', label: 'Morning', from: 6, to: 12 },
	{ id: 'afternoon', label: 'Afternoon', from: 12, to: 18 },
	{ id: 'evening', label: 'Evening', from: 18, to: 24 }
] as const;

export const bandTotals = (hours: readonly number[]) => BANDS.map((b) => ({ ...b, seconds: hours.slice(b.from, b.to).reduce((sum, s) => sum + s, 0) }));

export interface Weekday {
	total: number;
	/** How often the weekday is among the dates. */
	days: number;
	average: number;
}

/** Monday first. The average is over every time the weekday occurs, days with nothing counted included. */
export function weekdayAverages(dates: readonly string[], seconds: ReadonlyMap<string, number>): Weekday[] {
	const out = Array.from({ length: 7 }, () => ({ total: 0, days: 0, average: 0 }));
	for (const date of dates) {
		const day = out[weekdayIndex(date)];
		day.days++;
		day.total += seconds.get(date) ?? 0;
	}
	for (const day of out) day.average = day.days ? day.total / day.days : 0;
	return out;
}

/** Whether a day counts towards a streak: something was counted, and at least `least` seconds of it. */
export const qualifies = (seconds: number, least: number) => seconds > 0 && seconds >= least;

/** The most dates in a row that count towards a streak. `dates` are consecutive. */
export function longestRun(dates: readonly string[], seconds: ReadonlyMap<string, number>, least: number): number {
	let run = 0;
	let longest = 0;
	for (const date of dates) {
		run = qualifies(seconds.get(date) ?? 0, least) ? run + 1 : 0;
		longest = Math.max(longest, run);
	}
	return longest;
}

/** `below` is the first second that no longer belongs to the bucket. */
const LENGTHS = [
	{ label: 'None', below: 0 },
	{ label: '<15m', below: 900 },
	{ label: '15–30m', below: 1800 },
	{ label: '30–60m', below: 3600 },
	{ label: '1–2h', below: 7200 },
	{ label: '2–4h', below: 14400 },
	{ label: '4h+', below: Infinity }
];

/** How many of the dates had each length of counted time. */
export function dayLengths(dates: readonly string[], seconds: ReadonlyMap<string, number>): { label: string; days: number }[] {
	const out = LENGTHS.map((l) => ({ label: l.label, days: 0 }));
	for (const date of dates) {
		const s = seconds.get(date) ?? 0;
		out[s > 0 ? LENGTHS.findIndex((l) => s < l.below) : 0].days++;
	}
	return out;
}

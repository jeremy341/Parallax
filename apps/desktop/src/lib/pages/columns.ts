// Day and week totals as the columns of the "seen twice" chart (lib/charts/Mirror.svelte).
import { fromIso } from '$lib/data/analytics';
import { shortDate } from '$lib/data/format';
import type { DayTotal } from '$lib/data/types';

/** A few labels only, and none so close to the end that it would run past the chart. */
function tickAt(i: number, n: number) {
	const every = Math.ceil(n / 6);
	return i % every === 0 && i <= n - every / 2;
}

export const dayColumns = (days: DayTotal[]) =>
	days.map((d, i) => ({
		id: d.date,
		tick: tickAt(i, days.length) ? shortDate(d.date) : '',
		name: fromIso(d.date).toLocaleDateString('en-US', { weekday: 'long', month: 'short', day: 'numeric' }),
		up: d.counted_s,
		down: d.agent_s
	}));

export const weekColumns = (weeks: (DayTotal & { days: number })[]) =>
	weeks.map((w, i) => ({
		id: w.date,
		tick: tickAt(i, weeks.length) ? shortDate(w.date) : '',
		name: `Week from ${shortDate(w.date)}${w.days < 7 ? `, ${w.days} of 7 days in range` : ''}`,
		up: w.counted_s,
		down: w.agent_s
	}));

/** Seconds that fill one half: the largest value on either side, so both share one scale. */
export const tallest = (columns: { up: number; down: number | undefined }[]) => Math.max(1, ...columns.map((c) => Math.max(c.up, c.down ?? 0)));

// What the Prompts page draws under its total: words beside prompts, the length of a prompt by app, and which weekdays
// prompts were sent on. Counts and word counts only; the text of a prompt is never in a report.
import { agentName } from '../pages/agent-apps';
import { topAndRest, TOP_SLICES, weekdayIndex } from './analytics';

export interface AppPrompts {
	name: string;
	prompts: number;
	words: number;
}

export interface Words {
	/** Words per day, in the same order as the days asked for. */
	days: number[];
	apps: AppPrompts[];
}

/** The word counts of a report's prompt rows, over the days of a range. Apps go by the names the app prints. */
export function wordsOf(rows: readonly { date: string; agent: string; prompts: number; words: number }[], dates: readonly string[]): Words {
	const slot = new Map(dates.map((date, i) => [date, i]));
	const days = dates.map(() => 0);
	const apps = new Map<string, AppPrompts>();
	for (const row of rows) {
		const at = slot.get(row.date);
		if (at === undefined) continue;
		days[at] += row.words;
		const name = agentName(row.agent);
		const app = apps.get(name) ?? { name, prompts: 0, words: 0 };
		app.prompts += row.prompts;
		app.words += row.words;
		apps.set(name, app);
	}
	return { days, apps: [...apps.values()] };
}

/** Words per prompt for each app, longest first. An app with no word count at all has no length, not a length of zero. */
export function lengthByApp(apps: readonly AppPrompts[]): { rows: (AppPrompts & { average: number })[]; missing: string[] } {
	const sent = apps.filter((a) => a.prompts > 0);
	return {
		rows: sent
			.filter((a) => a.words > 0)
			.map((a) => ({ ...a, average: a.words / a.prompts }))
			.sort((a, b) => b.average - a.average || a.name.localeCompare(b.name)),
		missing: sent.filter((a) => a.words === 0).map((a) => a.name)
	};
}

export interface Weekday {
	/** How often this weekday is in the range. */
	days: number;
	prompts: number;
	/** Prompts on one such day, counting days with none. 0 where the range has no such day. */
	average: number;
}

/** Monday to Sunday. A 30-day range holds some weekdays five times and some four, so the averages are what compares. */
export function usualWeek(perDay: readonly { date: string; prompts: number }[]): Weekday[] {
	const week = Array.from({ length: 7 }, () => ({ days: 0, prompts: 0, average: 0 }));
	for (const day of perDay) {
		const at = week[weekdayIndex(day.date)];
		at.days++;
		at.prompts += day.prompts;
	}
	for (const at of week) at.average = at.days ? at.prompts / at.days : 0;
	return week;
}

/** The days that had a prompt, and the one that had most. The newest wins a tie. */
export function promptDays(perDay: readonly { date: string; prompts: number }[]) {
	const some = perDay.filter((d) => d.prompts > 0);
	return {
		active: some.length,
		days: perDay.length,
		busiest: some.reduce<{ date: string; prompts: number } | undefined>((best, d) => (!best || d.prompts >= best.prompts ? d : best), undefined)
	};
}

/** The apps of the share bar: the largest by prompts, and the rest together under " rest". */
export function appShares(perTool: readonly { name: string; prompts: number }[]): { name: string; prompts: number }[] {
	const { shown, rest } = topAndRest(perTool.map((t) => ({ name: t.name, counted_s: t.prompts })), TOP_SLICES);
	const out = shown.map((t) => ({ name: t.name, prompts: t.counted_s }));
	return rest > 0 ? [...out, { name: ' rest', prompts: rest }] : out;
}

/** A round top for an axis of counts and its ticks: at most four steps above zero. */
export function countScale(most: number): { top: number; ticks: number[] } {
	const most1 = Math.max(1, most);
	const power = 10 ** Math.floor(Math.log10(most1 / 4));
	const step = Math.max(1, [1, 2, 2.5, 5, 10].map((m) => m * power).find((s) => Number.isInteger(s) && most1 / s <= 4) ?? Math.ceil(most1 / 4));
	const count = Math.ceil(most1 / step);
	return { top: count * step, ticks: Array.from({ length: count + 1 }, (_, i) => i * step) };
}

/** Large counts on an axis: 20,000 is "20k". */
export const shortCount = (n: number) => (n >= 1000 ? `${Math.round(n / 100) / 10}k` : String(Math.round(n)));

// One week of this computer beside the one before, added up from the tracker's report. Nothing is counted here.
import { fromIso, shiftIso } from './analytics';
import { STREAK_SECONDS, streakOf, type LocalReport } from './local';

/** A day with at least this much counted time was worked. */
const WORKED = 60;

export interface WeekDay {
	date: string;
	counted_s: number;
	kinds: { kind: string; seconds: number }[];
}

export interface WeekSum {
	counted_s: number;
	days_worked: number;
	best: { date: string; counted_s: number } | null;
	/** The project with the most time among those that have a name. */
	top: { project: string; counted_s: number } | null;
}

export interface Week {
	/** Monday and Sunday */
	from: string;
	to: string;
	today: string;
	running: boolean;
	/** How many days of each week are set beside each other: all seven, or those up to today. */
	compared: number;
	days: WeekDay[];
	total: WeekSum;
	/** null when the week before is older than what is read, or nothing was counted before this one */
	previous: WeekSum | null;
	/** Days in a row of 15 minutes or more, up to today or the week's end. */
	streak: number;
	/** Whether there is an older week to go to. */
	earlier: boolean;
}

export const mondayOf = (date: string) => shiftIso(date, -((fromIso(date).getDay() + 6) % 7));

const span = (from: string, count: number) => Array.from({ length: count }, (_, i) => shiftIso(from, i));

function daysOf(report: LocalReport, dates: string[]): { days: WeekDay[]; projects: Map<string, number> } {
	const byDate = new Map(report.days.map((d) => [d.date, d.spans]));
	const projects = new Map<string, number>();
	const days = dates.map((date) => {
		const kinds = new Map<string, number>();
		let counted = 0;
		for (const s of byDate.get(date) ?? []) {
			const seconds = s.end - s.start;
			counted += seconds;
			kinds.set(s.class, (kinds.get(s.class) ?? 0) + seconds);
			if (s.project) projects.set(s.project, (projects.get(s.project) ?? 0) + seconds);
		}
		return { date, counted_s: counted, kinds: [...kinds].map(([kind, seconds]) => ({ kind, seconds })) };
	});
	return { days, projects };
}

function sum({ days, projects }: ReturnType<typeof daysOf>): WeekSum {
	const best = days.reduce<WeekDay | null>((top, d) => (d.counted_s > (top?.counted_s ?? 0) ? d : top), null);
	const top = [...projects].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))[0];
	return {
		counted_s: days.reduce((n, d) => n + d.counted_s, 0),
		days_worked: days.filter((d) => d.counted_s >= WORKED).length,
		best: best && { date: best.date, counted_s: best.counted_s },
		top: top ? { project: top[0], counted_s: top[1] } : null
	};
}

/** The week that holds `date`; a date ahead of today, or none, gives this week. */
export function weekOf(report: LocalReport, today: string, date?: string): Week {
	const now = mondayOf(today);
	const oldest = mondayOf(report.since);
	let from = date && /^\d{4}-\d{2}-\d{2}$/.test(date) ? mondayOf(date) : now;
	if (from > now) from = now;
	if (from < oldest) from = oldest;
	const running = from === now;
	const compared = running ? span(from, 7).filter((d) => d <= today).length : 7;

	const mine = daysOf(report, span(from, 7));
	const before = shiftIso(from, -7);
	const first = report.days.find((d) => d.spans.length)?.date;
	const previous = before >= report.since && first !== undefined && first < from ? sum(daysOf(report, span(before, compared))) : null;

	const byDate = new Map(daysOf(report, report.days.map((d) => d.date)).days.map((d) => [d.date, d.counted_s]));
	const end = running ? today : shiftIso(from, 6);
	// A past week's streak ends on its last day: a quiet last day ends it.
	const streak = running || (byDate.get(end) ?? 0) >= STREAK_SECONDS ? streakOf(byDate, end) : 0;

	return {
		from,
		to: shiftIso(from, 6),
		today,
		running,
		compared,
		days: mine.days,
		total: sum(mine),
		previous,
		streak,
		earlier: first !== undefined && first < from && from > oldest
	};
}

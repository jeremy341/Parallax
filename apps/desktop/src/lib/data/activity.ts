// Today's timeline and the counted-time breakdown. All x-coordinates are elapsed hours since the account's day began.
// Follows `site/src/app/activity.ts`. Agent runtime is only ever a lane of its own; nothing here adds it to counted time.
import { CLASSES } from './format';
import type { ClassId, Period, TodayDetail, TodaySpan } from './types';

/** Colours of the kinds of counted time, one per group (observed, estimated, joined), as in app.css. */
export const KIND_COLOUR: Record<ClassId, string> = {
	interaction: 'var(--cat-1)',
	docs: 'var(--cat-1)',
	typing: 'var(--cat-2)',
	reading: 'var(--cat-2)',
	bridge: 'var(--cat-3)',
	trip: 'var(--cat-3)',
	editing: 'var(--cat-1)',
	testing: 'var(--cat-1)',
	terminal: 'var(--cat-1)',
	other: 'var(--cat-other)'
};
export const KIND_ORDER = Object.keys(KIND_COLOUR) as ClassId[];

export function mergePeriods(list: readonly Period[], start = 0, end = Infinity): Period[] {
	const sorted = list
		.filter((p) => Number.isFinite(p.start_h) && Number.isFinite(p.end_h))
		.map((p) => ({ start_h: Math.max(start, p.start_h), end_h: Math.min(end, p.end_h) }))
		.filter((p) => p.end_h > p.start_h)
		.sort((a, b) => a.start_h - b.start_h || a.end_h - b.end_h);
	const out: Period[] = [];
	for (const interval of sorted) {
		const last = out[out.length - 1];
		if (last && interval.start_h <= last.end_h) last.end_h = Math.max(last.end_h, interval.end_h);
		else out.push({ ...interval });
	}
	return out;
}

export function overlapPeriods(a: readonly Period[], b: readonly Period[]): Period[] {
	const out: Period[] = [];
	let i = 0;
	let j = 0;
	while (i < a.length && j < b.length) {
		const start_h = Math.max(a[i].start_h, b[j].start_h);
		const end_h = Math.min(a[i].end_h, b[j].end_h);
		if (end_h > start_h) out.push({ start_h, end_h });
		if (a[i].end_h <= b[j].end_h) i++;
		else j++;
	}
	return out;
}

export const secondsIn = (periods: readonly Period[]) => Math.round(periods.reduce((s, p) => s + Math.max(0, p.end_h - p.start_h) * 3600, 0));

export interface BreakdownRow {
	id: ClassId;
	label: string;
	note: string;
	colour: string;
	seconds: number;
}
export interface Breakdown {
	rows: BreakdownRow[];
	seconds: number;
	/** True when the same second is in two categories: the split is then not charted. */
	overlaps: boolean;
}

/** Counted time by kind from today's spans. The API carves overlaps into single-category periods. */
export function countedBreakdown(spans: TodaySpan[], dayHours: number): Breakdown {
	// Compare unrounded seconds: rounding each kind first can push the sum past the union and look like an overlap.
	const exact = (list: Period[]) => list.reduce((s, p) => s + (p.end_h - p.start_h) * 3600, 0);
	// A kind added by a newer server is still counted time: it goes to "Other" rather than out of the split.
	const kindOf = (id: string): ClassId => (Object.hasOwn(CLASSES, id) ? (id as ClassId) : 'other');
	const measured = KIND_ORDER.flatMap((id) => {
		const seconds = exact(mergePeriods(spans.filter((p) => kindOf(p.class) === id), 0, dayHours));
		return seconds > 0 ? [{ id, label: CLASSES[id].label, note: CLASSES[id].note, colour: KIND_COLOUR[id], seconds }] : [];
	});
	const sum = measured.reduce((total, row) => total + row.seconds, 0);
	const union = exact(mergePeriods(spans, 0, dayHours));
	const rows = measured.map((row) => ({ ...row, seconds: Math.round(row.seconds) }));
	return { rows, seconds: Math.round(sum), overlaps: sum - union > 0.01 };
}

export interface Clock {
	hours: number; // length of the day in hours (24, or 23 / 25 on a daylight-saving day)
	label: (hour: number, precise?: boolean) => string;
	timezone: string | undefined;
}

export function activityClock(detail?: TodayDetail): Clock {
	const start = detail?.day_start_ts;
	const end = detail?.day_end_ts;
	const elapsed = start !== undefined && end !== undefined ? (end - start) / 3600 : 24;
	const hours = Number.isFinite(elapsed) && elapsed >= 22 && elapsed <= 26 ? elapsed : 24;
	let wall: Intl.DateTimeFormat | undefined;
	let exact: Intl.DateTimeFormat | undefined;
	if (start !== undefined && Number.isFinite(start) && detail?.timezone) {
		try {
			const base = { timeZone: detail.timezone, hour: '2-digit', minute: '2-digit', hourCycle: 'h23' } as const;
			wall = new Intl.DateTimeFormat('en-GB', base);
			exact = new Intl.DateTimeFormat('en-GB', { ...base, second: '2-digit' });
		} catch {
			/* An older runtime may not know every IANA timezone name: fall back to elapsed time. */
		}
	}
	const two = (n: number) => String(n).padStart(2, '0');
	const label = (hour: number, precise = false) => {
		if (wall && start !== undefined) {
			const step = precise ? 1 : 60;
			const t = Math.round((start + hour * 3600) / step) * step * 1000;
			const time = (precise ? (exact ?? wall) : wall).format(t);
			if (hour === hours && /^00:00/.test(time)) return time.replace(/^00/, '24');
			return time;
		}
		const seconds = precise ? Math.round(hour * 3600) : Math.round(hour * 60) * 60;
		return `${two(Math.floor(seconds / 3600))}:${two(Math.floor(seconds / 60) % 60)}${precise ? ':' + two(seconds % 60) : ''}`;
	};
	return { hours, label, timezone: wall ? detail?.timezone : undefined };
}

/** The window the timeline opens on: around counted work and agent runs, padded, snapped to quarter hours. */
export function activityDomain(periods: readonly Period[], hours: number, fullDay = false): [number, number] {
	const STEP = 0.25;
	if (fullDay || periods.length === 0) return [0, hours];
	let first = hours;
	let last = 0;
	for (const p of periods) {
		if (!Number.isFinite(p.start_h) || !Number.isFinite(p.end_h) || p.end_h <= p.start_h) continue;
		first = Math.min(first, Math.max(0, p.start_h));
		last = Math.max(last, Math.min(hours, p.end_h));
	}
	if (first >= last) return [0, hours];
	const padding = Math.min(0.75, Math.max(STEP, (last - first) * 0.04));
	const start = Math.min(first - padding, (first + last) / 2 - 1);
	const end = Math.max(last + padding, (first + last) / 2 + 1);
	let lo = Math.max(0, Math.floor(start / STEP) * STEP);
	let hi = Math.min(hours, Math.ceil(end / STEP) * STEP);
	if (hi - lo < 2) {
		lo = Math.max(0, Math.min(lo, hi - 2));
		hi = Math.min(hours, Math.max(hi, lo + 2));
	}
	return [lo, hi];
}

export function activityTicks(start: number, end: number): number[] {
	const width = end - start;
	const interval = [0.25, 0.5, 1, 2, 3, 4, 6].find((step) => width / step <= 6) ?? 6;
	const ticks = [start];
	for (let tick = Math.ceil(start / interval) * interval; tick < end; tick += interval) {
		if (tick - start >= width / 8 && end - tick >= width / 8) ticks.push(tick);
	}
	ticks.push(end);
	return ticks;
}

export type LaneId = 'human' | 'assisted' | 'agent';

/** Presentation groups, not accounting rules. Never infer AI assistance from simultaneous runtime. */
export const LANES: { id: LaneId; label: string; counted: boolean; note: string }[] = [
	{ id: 'human', label: 'Human work', counted: true, note: 'Counted time from editing, testing, terminal, documentation and joined gaps.' },
	{ id: 'assisted', label: 'AI-assisted work', counted: true, note: 'Counted time from agent-linked classes: observed interaction, prompt writing and reply reading. Not inferred from overlap with agent runtime.' },
	{ id: 'agent', label: 'Agent runtime', counted: false, note: 'When an agent turn was running. Not counted and never added to your time.' }
];
const ASSISTED = new Set<ClassId>(['interaction', 'typing', 'reading']);

export interface Interval extends Period {
	lane: LaneId;
	kind?: ClassId; // for counted intervals
}

export interface Timeline {
	clock: Clock;
	/** Counted intervals, each in one lane. */
	counted: Interval[];
	/** undefined: the server did not report when the agent ran. That is not "no agent". */
	agent: Interval[] | undefined;
	/** Seconds of counted time that fell while an agent ran; undefined when agent times are not reported. */
	together_s: number | undefined;
	counted_s: number;
	agent_s: number | undefined;
	/** Every interval for the "activity as a table" alternative, oldest first. */
	all: Interval[];
}

export function buildTimeline(spans: TodaySpan[], detail?: TodayDetail): Timeline {
	const clock = activityClock(detail);
	const counted: Interval[] = spans
		.filter((s) => Number.isFinite(s.start_h) && Number.isFinite(s.end_h) && s.end_h > s.start_h)
		.map((s) => ({ start_h: Math.max(0, s.start_h), end_h: Math.min(clock.hours, s.end_h), kind: s.class, lane: ASSISTED.has(s.class) ? ('assisted' as const) : ('human' as const) }))
		.filter((s) => s.end_h > s.start_h)
		.sort((a, b) => a.start_h - b.start_h);
	const agent = detail?.agent === undefined ? undefined : mergePeriods(detail.agent, 0, clock.hours).map((p) => ({ ...p, lane: 'agent' as const }));
	const union = mergePeriods(counted, 0, clock.hours);
	return {
		clock,
		counted,
		agent,
		together_s: agent === undefined ? undefined : secondsIn(overlapPeriods(union, agent)),
		counted_s: secondsIn(union),
		agent_s: agent === undefined ? undefined : secondsIn(agent),
		all: [...counted, ...(agent ?? [])].sort((a, b) => a.start_h - b.start_h || a.end_h - b.end_h)
	};
}

/** What is going on at one moment (hours since the day began): used by the hover and keyboard reading. */
export interface Moment {
	hour: number;
	counted: Interval | undefined;
	agent: boolean | undefined;
}
export function momentAt(t: Timeline, hour: number): Moment {
	const counted = t.counted.find((p) => p.start_h <= hour && hour < p.end_h);
	const agent = t.agent === undefined ? undefined : t.agent.some((p) => p.start_h <= hour && hour < p.end_h);
	return { hour, counted, agent };
}

/** Does the same thing hold from this minute to the next stretch boundary? Used to read a "minute-level range". */
export function stretchAround(t: Timeline, hour: number): { start_h: number; end_h: number } | undefined {
	const edges = new Set<number>();
	for (const p of t.all) {
		edges.add(p.start_h);
		edges.add(p.end_h);
	}
	const sorted = [...edges].sort((a, b) => a - b);
	const lo = [...sorted].reverse().find((e) => e <= hour);
	const hi = sorted.find((e) => e > hour);
	return lo === undefined || hi === undefined ? undefined : { start_h: lo, end_h: hi };
}

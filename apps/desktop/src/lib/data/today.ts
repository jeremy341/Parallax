// What the Today page draws under its top card: counted time hour by hour and app by app, the day's running total
// beside the usual one, and the apps each project took. It only regroups counted time. Nothing here reads agent runtime.
import { duration } from './format';
import { accountsFor, emptySplit } from './split';
import type { Entry, TodaySpan } from './types';

/** The spans in order with no second twice: where two overlap, the one that started first keeps it. */
export function carve(spans: readonly TodaySpan[], hours: number): TodaySpan[] {
	const out: TodaySpan[] = [];
	let covered = 0;
	const sorted = spans.filter((s) => Number.isFinite(s.start_h) && Number.isFinite(s.end_h)).sort((a, b) => a.start_h - b.start_h || a.end_h - b.end_h);
	for (const span of sorted) {
		const start_h = Math.max(span.start_h, covered);
		const end_h = Math.min(span.end_h, hours);
		if (end_h <= start_h) continue;
		out.push({ ...span, start_h, end_h });
		covered = end_h;
	}
	return out;
}

export interface HourColumn {
	/** Hours since the day began. */
	hour: number;
	seconds: number;
	/** Seconds per app or editor; "" is time with no name. */
	apps: Map<string, number>;
}

/** One column per hour, from the first counted one to the last: at least six, padded backwards so that none stands for
 * an hour that hasn't happened yet. An interval that crosses an hour is split at it. */
export function hourColumns(spans: readonly TodaySpan[], hours: number): HourColumn[] {
	const pieces = carve(spans, hours);
	if (!pieces.length) return [];
	const last = Math.ceil(pieces[pieces.length - 1].end_h);
	const first = Math.max(0, Math.min(Math.floor(pieces[0].start_h), last - 6));
	const columns: HourColumn[] = Array.from({ length: Math.max(last, first + 6) - first }, (_, i) => ({ hour: first + i, seconds: 0, apps: new Map() }));
	for (const piece of pieces) {
		const app = piece.tool ?? '';
		for (let hour = Math.floor(piece.start_h); hour < piece.end_h; hour++) {
			const column = columns[hour - first];
			const seconds = (Math.min(piece.end_h, hour + 1) - Math.max(piece.start_h, hour)) * 3600;
			column.seconds += seconds;
			column.apps.set(app, (column.apps.get(app) ?? 0) + seconds);
		}
	}
	return columns;
}

/** A total reached by a time of day. */
export interface Point {
	h: number;
	seconds: number;
}

/** Today's running total: flat while nothing was counted and rising while something was, from `from` to `until`. */
export function runningTotal(spans: readonly TodaySpan[], hours: number, from: number, until: number): Point[] {
	const out: Point[] = [{ h: from, seconds: 0 }];
	let seconds = 0;
	for (const piece of carve(spans, hours)) {
		out.push({ h: piece.start_h, seconds });
		seconds += (piece.end_h - piece.start_h) * 3600;
		out.push({ h: piece.end_h, seconds });
	}
	if (until > out[out.length - 1].h) out.push({ h: until, seconds });
	return out;
}

/** The usual day's running total, from counted seconds per hour. It is only known at whole hours, so it is a stair:
 * flat through each hour and up at its end. */
export function usualStair(perHour: readonly number[]): Point[] {
	const out: Point[] = [{ h: 0, seconds: 0 }];
	let seconds = 0;
	perHour.forEach((s, hour) => {
		out.push({ h: hour + 1, seconds });
		seconds += s;
		if (s > 0) out.push({ h: hour + 1, seconds });
	});
	return out;
}

/** The total reached at `h`, along a line of points. */
export function totalAt(points: readonly Point[], h: number): number {
	let i = points.length - 1;
	while (i > 0 && points[i].h > h) i--;
	const a = points[i];
	const b = points[i + 1];
	if (!b || h <= a.h || b.h === a.h) return a.seconds;
	return a.seconds + ((h - a.h) / (b.h - a.h)) * (b.seconds - a.seconds);
}

/** The hours the running total's axis spans: from the first hour either line has something in, to the end of the day
 * where there is a usual one to reach, and otherwise to now. At least six of them. */
export function paceHours(firsts: readonly number[], now: number, hours: number, usual: boolean): { from: number; to: number } {
	const to = usual ? hours : Math.min(hours, Math.max(6, Math.ceil(now)));
	// Never later than now: today's line starts at the axis's first hour, and must not start in the future.
	const first = Math.floor(Math.min(now, ...firsts));
	return { from: Math.max(0, Math.min(first, to - 6)), to };
}

const MINUTES = [1, 2, 5, 10, 15, 20, 30, 60, 120, 180, 240, 360];

/** A round top for a time axis and its ticks, in seconds: four steps at most above zero. */
export function timeScale(most: number): { top: number; ticks: number[] } {
	const step = (MINUTES.find((m) => Math.ceil(most / (m * 60)) <= 4) ?? MINUTES[MINUTES.length - 1]) * 60;
	const count = Math.max(1, Math.ceil(most / step));
	return { top: count * step, ticks: Array.from({ length: count + 1 }, (_, i) => i * step) };
}

/** An axis tick: whole hours without the empty minutes. */
export const tickLabel = (seconds: number) => (seconds > 0 && seconds % 3600 === 0 ? `${seconds / 3600}h` : duration(seconds));

/** Whether parts add up to a total closely enough to be drawn as its split (see `accountsFor`). */
export const addsUp = (seconds: number, total: number) => accountsFor({ ...emptySplit(), other: seconds }, total);

/** Counted seconds per app for each project on one day, from the hourly history. */
export function appsByProject(history: readonly Entry[], date: string): Map<string, Map<string, number>> {
	const out = new Map<string, Map<string, number>>();
	for (const e of history) {
		if (e.date !== date || e.counted_s <= 0) continue;
		let apps = out.get(e.project);
		if (!apps) out.set(e.project, (apps = new Map()));
		apps.set(e.editor, (apps.get(e.editor) ?? 0) + e.counted_s);
	}
	return out;
}

/** The seconds of each name in `ids`, in that order. A name that isn't listed goes to the last one, "Other". */
export function inOrder(seconds: ReadonlyMap<string, number>, ids: readonly string[]): number[] {
	const out = ids.map(() => 0);
	for (const [name, s] of seconds) {
		const at = ids.indexOf(name);
		out[at < 0 ? ids.length - 1 : at] += s;
	}
	return out;
}

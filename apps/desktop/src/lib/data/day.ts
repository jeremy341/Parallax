// One day of this computer in order: the tracker's stretches, with notes and snapshots at their times.
import type { LocalReport } from './local';

/** Stretches of the same work this close together are one. */
const JOIN_S = 60;

export interface Stretch {
	/** unix seconds */
	start: number;
	end: number;
	/** Counted time in it, without the small gaps joined over. */
	counted_s: number;
	project: string | null;
	class: string;
}

export function stretchesOf(report: LocalReport, date: string): Stretch[] {
	const spans = [...(report.days.find((d) => d.date === date)?.spans ?? [])].sort((a, b) => a.start - b.start);
	const out: Stretch[] = [];
	for (const s of spans) {
		const last = out.at(-1);
		if (last && last.project === s.project && last.class === s.class && s.start - last.end <= JOIN_S) {
			last.end = Math.max(last.end, s.end);
			last.counted_s += s.end - s.start;
		} else {
			out.push({ start: s.start, end: s.end, counted_s: s.end - s.start, project: s.project, class: s.class });
		}
	}
	return out;
}

export type DayItem<N, S> = { at: number; key: string } & ({ stretch: Stretch } | { note: N } | { snapshot: S });

/** The local date of a moment given in unix milliseconds. */
export function dateOf(ms: number): string {
	const d = new Date(ms);
	const two = (n: number) => String(n).padStart(2, '0');
	return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
}

export function timelineOf<N extends { id: number; at_ms: number }, S extends { id: string; at_ms: number }>(stretches: readonly Stretch[], notes: readonly N[], snapshots: readonly S[], date: string): DayItem<N, S>[] {
	const items: DayItem<N, S>[] = [
		...stretches.map((stretch) => ({ at: stretch.start, key: `s${stretch.start}`, stretch })),
		...notes.filter((n) => dateOf(n.at_ms) === date).map((note) => ({ at: note.at_ms / 1000, key: `n${note.id}`, note })),
		...snapshots.filter((s) => dateOf(s.at_ms) === date).map((snapshot) => ({ at: snapshot.at_ms / 1000, key: `p${snapshot.id}`, snapshot }))
	];
	return items.sort((a, b) => a.at - b.at);
}

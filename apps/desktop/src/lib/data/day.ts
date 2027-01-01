// One day of this computer in order: the tracker's stretches.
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

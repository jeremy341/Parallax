// Today's counted spans as one lane per app: what was used when.
import { OTHER_COLOUR } from '../data/analytics';
import { colourOf } from '../data/parts';
import { unreported } from '../data/format';
import type { TodaySpan } from '../data/types';

/** Spans of one app and project this close together are drawn as one block. */
const JOIN_H = 1 / 60;

export interface Block {
	start_h: number;
	end_h: number;
	/** The counted time inside it, which leaves out the joins. */
	seconds: number;
	project: string;
}

export interface Lane {
	name: string; // "" when the tracker could not say
	label: string;
	colour: string;
	seconds: number;
	blocks: Block[];
}

/** Lanes by counted time, largest first, and the whole hours they run from and to, at least six apart. */
export function lanesOf(spans: readonly TodaySpan[], hours: number): { from: number; to: number; lanes: Lane[] } {
	const lanes = new Map<string, Lane>();
	const some = spans.filter((s) => s.end_h > s.start_h).sort((a, b) => a.start_h - b.start_h);
	for (const s of some) {
		const name = s.tool ?? '';
		let lane = lanes.get(name);
		if (!lane) {
			const label = unreported(name);
			lane = { name, label, colour: name === '' ? OTHER_COLOUR : colourOf('editor', name, label), seconds: 0, blocks: [] };
			lanes.set(name, lane);
		}
		const seconds = (s.end_h - s.start_h) * 3600;
		lane.seconds += seconds;
		const project = s.project ?? '';
		const last = lane.blocks.at(-1);
		if (last && last.project === project && s.start_h - last.end_h <= JOIN_H) {
			last.end_h = Math.max(last.end_h, s.end_h);
			last.seconds += seconds;
		} else {
			lane.blocks.push({ start_h: s.start_h, end_h: s.end_h, seconds, project });
		}
	}
	if (some.length === 0) return { from: 0, to: 0, lanes: [] };
	const to = Math.min(hours, Math.ceil(Math.max(...some.map((s) => s.end_h))));
	const from = Math.max(0, Math.min(Math.floor(some[0].start_h), to - 6));
	return { from, to: Math.max(to, from + 6), lanes: [...lanes.values()].sort((a, b) => b.seconds - a.seconds) };
}

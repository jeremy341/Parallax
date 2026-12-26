// Columns per day or per Monday-start week, with the counted split where history entries give it. Same as the site's.
import { weekStart } from './analytics';
import { shortDate } from './format';
import { emptySplit, groupOf, type Split } from './split';
import type { DayTotal, Entry } from './types';

export interface Column {
	key: string;
	label: string;
	counted_s: number;
	agent_s: number;
	/** Left out when the parts are not known: the column is then one neutral piece. */
	split?: Split;
}

export function columnsOf(days: DayTotal[], entries?: Entry[], weekly = false): Column[] {
	const splits = new Map<string, Split>();
	for (const e of entries ?? []) {
		const key = weekly ? weekStart(e.date) : e.date;
		let split = splits.get(key);
		if (!split) splits.set(key, (split = emptySplit()));
		split[groupOf(e.kind)] += e.counted_s;
	}
	const out = new Map<string, Column>();
	for (const d of days) {
		const key = weekly ? weekStart(d.date) : d.date;
		const column = out.get(key);
		if (column) {
			column.counted_s += d.counted_s;
			column.agent_s += d.agent_s;
		} else {
			out.set(key, { key, label: shortDate(d.date), counted_s: d.counted_s, agent_s: d.agent_s, split: splits.get(key) });
		}
	}
	return [...out.values()];
}

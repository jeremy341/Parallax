import type { Split } from '$lib/data/split';

export interface Part {
	id: string;
	label: string;
	seconds: number;
	colour: string;
	/** Said when the part is pointed at or focused. */
	note?: string;
}

export interface SplitRow {
	key: string;
	label: string;
	seconds: number;
	/** Left out when the split is not known: the bar is then one neutral piece. */
	split?: Split;
	href?: string;
}

export interface SeriesRow {
	key: string;
	label: string;
	value: number;
	/** Defaults to the value as a duration. */
	text?: string;
	note?: string;
	/** Agent runtime. */
	striped?: boolean;
	/** The name's own colour, for a language or an app. Without it the bar is neutral. */
	colour?: string;
	title?: string;
	href?: string;
}

export interface Fact {
	label: string;
	value: string;
	note?: string;
	title?: string;
	striped?: boolean;
	missing?: boolean;
}

// The date range and the filters (project, language, editor, system) shared by the analytics pages.
// They live in the address (`?range=30&project=a&project=b`), like the website, and are remembered while the app is
// open so that moving from Trends to Habits keeps the same view. Inside one filter the choices are OR, between
// filters AND; none ticked means All; `project=` is the value "no project".
import { untrack } from 'svelte';
import { goto } from '$app/navigation';
import {
	applyFilters,
	datesIn,
	DEFAULT_RANGE,
	filtersFrom,
	FILTERS,
	isRangeId,
	RANGES,
	writeFilters,
	type FilterKey,
	type Filters,
	type RangeId
} from './analytics';
import type { Dashboard, Entry } from './types';

const KEYS = ['range', 'from', 'to', ...FILTERS.map(([k]) => k)];

class ViewState {
	range = $state<RangeId>(DEFAULT_RANGE);
	from = $state('');
	to = $state('');
	filters = $state<Filters>({});
	/** Values named by an address that the history lacks. They stay in the lists so unticking never loses a row. */
	named = $state<Filters>({});

	get rangeLabel() {
		return RANGES.find(([id]) => id === this.range)![1];
	}

	/** Take the address if it names a view; otherwise write the remembered view into it. Call from each page. */
	attach(url: URL, path: string) {
		// Only the address may re-run an effect that calls this, never our own state (or choosing the default loops).
		untrack(() => this.#attach(url, path));
	}

	#attach(url: URL, path: string) {
		const has = KEYS.some((k) => url.searchParams.has(k));
		if (has) {
			const r = url.searchParams.get('range');
			this.range = isRangeId(r) ? r : DEFAULT_RANGE;
			this.from = isoDate(url.searchParams.get('from'));
			this.to = isoDate(url.searchParams.get('to'));
			this.filters = filtersFrom(url.searchParams);
			this.named = structuredClone($state.snapshot(this.filters));
		} else if (this.range !== DEFAULT_RANGE || Object.values(this.filters).some((v) => v?.length)) {
			this.#write(path);
		}
	}

	setRange(range: RangeId, from = '', to = '', path?: string) {
		this.range = range;
		this.from = range === 'custom' ? from : '';
		this.to = range === 'custom' ? to : '';
		this.#write(path);
	}

	setFilter(key: FilterKey, values: string[], path?: string) {
		this.filters = { ...this.filters, [key]: values.length ? values : undefined };
		this.#write(path);
	}

	clearFilters(path?: string) {
		this.filters = {};
		this.#write(path);
	}

	get filterCount() {
		return FILTERS.reduce((n, [key]) => n + (this.filters[key]?.length ? 1 : 0), 0);
	}

	#write(path?: string) {
		if (typeof window === 'undefined') return;
		const url = new URL(window.location.href);
		if (path) url.pathname = path;
		for (const k of ['range', 'from', 'to']) url.searchParams.delete(k);
		if (this.range !== DEFAULT_RANGE) url.searchParams.set('range', this.range);
		if (this.range === 'custom') {
			if (this.from) url.searchParams.set('from', this.from);
			if (this.to) url.searchParams.set('to', this.to);
		}
		writeFilters(url.searchParams, $state.snapshot(this.filters) as Filters);
		void stay(url);
	}
}

/** "" unless the address holds a plain YYYY-MM-DD date. */
const isoDate = (v: string | null) => (v && /^\d{4}-\d{2}-\d{2}$/.test(v) ? v : '');

/**
 * Writes the view into the address without moving the reader. The shell treats every navigation as a new page and
 * scrolls to the top and focuses it, which would close the keyboard's place in an open filter after each tick.
 */
async function stay(url: URL) {
	const focused = document.activeElement as HTMLElement | null;
	const scroller = document.getElementById('main')?.parentElement;
	const top = scroller?.scrollTop ?? 0;
	await goto(url, { replaceState: true, keepFocus: true, noScroll: true });
	if (scroller) scroller.scrollTop = top;
	if (focused?.isConnected && focused !== document.body) focused.focus({ preventScroll: true });
}

export const view = new ViewState();

/** The query string that carries the current view to another page, e.g. `?range=7&project=a`. */
export function viewQuery(): string {
	const params = new URLSearchParams();
	if (view.range !== DEFAULT_RANGE) params.set('range', view.range);
	if (view.range === 'custom') {
		if (view.from) params.set('from', view.from);
		if (view.to) params.set('to', view.to);
	}
	writeFilters(params, $state.snapshot(view.filters) as Filters);
	const text = params.toString();
	return text ? `?${text}` : '';
}

export interface Selection {
	/** Every date in the chosen range, oldest first. */
	dates: string[];
	/** History in the range with the filters applied. undefined: the server does not send history. */
	entries: Entry[] | undefined;
	/** The last 12 months with the filters applied, whatever the range. */
	lastYear: Entry[] | undefined;
}

export function select(data: Dashboard): Selection {
	const dates = datesIn(view.range, data.today.date, view.from || undefined, view.to || undefined);
	const filters = $state.snapshot(view.filters) as Filters;
	return {
		dates,
		entries: data.history && applyFilters(data.history, filters, dates),
		lastYear: data.history && applyFilters(data.history, filters, datesIn('365', data.today.date))
	};
}

/** The values a filter can take: every value in the history, plus any the address named. */
export function filterChoices(data: Dashboard, key: FilterKey): string[] {
	const found = data.history
		? data.history.map((e) => e[key])
		: key === 'project'
			? data.projects.map((p) => p.name)
			: key === 'language'
				? data.languages.map((l) => l.name)
				: key === 'os'
					? data.devices.map((d) => d.os)
					: [];
	return [...new Set([...found, ...(view.named[key] ?? [])])];
}

// The dashboard, loaded once and shared by Today, Projects, Trends, Languages & Tools and Habits.
import { untrack } from 'svelte';
import { Loader } from './load.svelte';
import { getSource, setSource, sourceFromQuery, type DataSource } from './source';

const SAMPLE_KEY = 'parallax.sample';

/** `?sample=<state>` on any address chooses a sample state and keeps it for the session; `?sample=off` clears it. */
function applySampleFromAddress(url: URL): void {
	let wanted = url.searchParams.get('sample');
	try {
		if (wanted === 'off') sessionStorage.removeItem(SAMPLE_KEY);
		else if (wanted) sessionStorage.setItem(SAMPLE_KEY, wanted);
		else wanted = sessionStorage.getItem(SAMPLE_KEY);
	} catch {
		/* Storage can be unavailable: the query still works for this page. */
	}
	if (wanted === 'off') wanted = null;
	// sourceFromQuery builds a new source each time, so compare the wanted state: otherwise every change of
	// address (each filter tick) would swap the source and reload the page from scratch.
	if (wanted === applied) return;
	applied = wanted;
	setSource(sourceFromQuery(new URLSearchParams(wanted ? { sample: wanted } : {})));
}
let applied: string | null = null;

/** A tracker report this old is read again when a page is opened or the window comes back. */
const STALE_MS = 60_000;

class DashboardStore {
	#loader = new Loader((signal) => getSource().dashboard(signal), () => getSource().timeoutMs);
	#loadedFrom: DataSource | undefined;
	#loadedAt = 0;

	get state() {
		return this.#loader.state;
	}
	/** True while the numbers are sample data. Show the marker whenever this is true. */
	get isSample() {
		return this.#kind === 'mock';
	}
	/** True while the numbers are what this computer's tracker counted. Say so wherever they are shown. */
	get isLocal() {
		return this.#kind === 'local';
	}
	/** True while newer numbers are being read behind the ones shown. */
	get refreshing() {
		return this.#refreshing;
	}
	get sourceLabel() {
		return this.#label;
	}
	/** What a page header says about where the numbers are from, when they are this computer's. */
	get note() {
		if (!this.isLocal) return undefined;
		const state = this.#loader.state;
		return {
			rule: state.status === 'ready' ? state.data.local?.rule : undefined,
			busy: this.#refreshing || state.status === 'loading',
			onrefresh: () => this.refresh()
		};
	}
	#kind = $state(getSource().kind);
	#label = $state(getSource().label);
	#refreshing = $state(false);
	#sync() {
		this.#kind = getSource().kind;
		this.#label = getSource().label;
	}

	/** Loads once; loads again when the source changed (e.g. a sample state in the address). */
	ensure(url?: URL) {
		untrack(() => this.#ensure(url));
	}
	#ensure(url?: URL) {
		if (url) applySampleFromAddress(url);
		this.#sync();
		if (this.#loadedFrom !== getSource()) void this.#load();
		else this.refreshIfStale();
	}
	async #load(quiet = false) {
		this.#loadedFrom = getSource();
		this.#loadedAt = Date.now();
		this.#refreshing = quiet;
		await this.#loader.run(quiet);
		this.#refreshing = false;
	}
	retry() {
		void this.#load();
	}
	/** Reads again behind the shown numbers. */
	refresh() {
		void this.#load(this.#loader.state.status === 'ready');
	}
	refreshIfStale() {
		if (this.#loadedFrom?.kind === 'local' && this.#loader.state.status === 'ready' && Date.now() - this.#loadedAt > STALE_MS) this.refresh();
	}
}

export const dashboard = new DashboardStore();

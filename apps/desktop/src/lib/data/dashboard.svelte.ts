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

class DashboardStore {
	#loader = new Loader((signal) => getSource().dashboard(signal));
	#loadedFrom: DataSource | undefined;

	get state() {
		return this.#loader.state;
	}
	/** True while the numbers are sample data. Show the marker whenever this is true. */
	get isSample() {
		return this.#mock;
	}
	get sourceLabel() {
		return this.#label;
	}
	#mock = $state(getSource().kind === 'mock');
	#label = $state(getSource().label);
	#sync() {
		this.#mock = getSource().kind === 'mock';
		this.#label = getSource().label;
	}

	/** Loads once; loads again when the source changed (e.g. a sample state in the address). */
	ensure(url?: URL) {
		untrack(() => this.#ensure(url));
	}
	#ensure(url?: URL) {
		if (url) applySampleFromAddress(url);
		this.#sync();
		if (this.#loadedFrom !== getSource()) {
			this.#loadedFrom = getSource();
			void this.#loader.run();
		}
	}
	retry() {
		this.#loadedFrom = getSource();
		void this.#loader.run();
	}
}

export const dashboard = new DashboardStore();

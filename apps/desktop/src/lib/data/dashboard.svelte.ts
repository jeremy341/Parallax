// The dashboard, loaded once and shared by Today, Projects, Trends, Languages & Tools and Habits.
import { untrack } from 'svelte';
import { Loader } from './load.svelte';
import { getSource, setSource, sourceFromQuery, type DataSource } from './source';

const SAMPLE_KEY = 'parallax.sample';

/** `?sample=<state>` on any address chooses a sample state and keeps it for the session; `?sample=off` clears it. */
function applySampleFromAddress(url: URL): boolean {
	let wanted = url.searchParams.get('sample');
	try {
		if (wanted === 'off') sessionStorage.removeItem(SAMPLE_KEY);
		else if (wanted) sessionStorage.setItem(SAMPLE_KEY, wanted);
		else wanted = sessionStorage.getItem(SAMPLE_KEY);
	} catch {
		/* Storage can be unavailable: the query still works for this page. */
	}
	if (wanted === 'off') wanted = null;
	const next = sourceFromQuery(new URLSearchParams(wanted ? { sample: wanted } : {}));
	const changed = next !== getSource();
	if (changed) setSource(next);
	return changed;
}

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

// A tiny loading state shared by every page: loading → ready or error, with retry and a timeout.
import { DataError } from './source';

export type Load<T> = { status: 'loading' } | { status: 'ready'; data: T } | { status: 'error'; error: DataError };

const TIMEOUT_MS = 12_000;

function toDataError(e: unknown): DataError {
	if (e instanceof DataError) return e;
	return new DataError('failed', e instanceof Error && e.message ? e.message : 'Something went wrong while loading.');
}

export class Loader<T> {
	state = $state.raw<Load<T>>({ status: 'loading' });
	#fetch: (signal: AbortSignal) => Promise<T>;
	#controller: AbortController | undefined;
	#run = 0;

	constructor(fetcher: (signal: AbortSignal) => Promise<T>) {
		this.#fetch = fetcher;
	}

	/** (Re)load. Calling it again cancels the request in flight. `quiet` keeps the shown data while refreshing. */
	async run(quiet = false): Promise<void> {
		this.#controller?.abort();
		const controller = new AbortController();
		this.#controller = controller;
		const run = ++this.#run;
		if (!quiet || this.state.status !== 'ready') this.state = { status: 'loading' };
		const timer = setTimeout(() => controller.abort('timeout'), TIMEOUT_MS);
		try {
			const data = await this.#fetch(controller.signal);
			if (run === this.#run) this.state = { status: 'ready', data };
		} catch (e) {
			if (run !== this.#run) return; // replaced by a newer request
			if (controller.signal.aborted && controller.signal.reason === 'timeout') {
				this.state = { status: 'error', error: new DataError('unreachable', 'The server took too long to answer.') };
			} else if (e instanceof DOMException && e.name === 'AbortError') {
				return;
			} else {
				this.state = { status: 'error', error: toDataError(e) };
			}
		} finally {
			clearTimeout(timer);
		}
	}

	cancel() {
		this.#run++;
		this.#controller?.abort();
	}
}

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

	#timeout: () => number | undefined;

	constructor(fetcher: (signal: AbortSignal) => Promise<T>, timeout: () => number | undefined = () => undefined) {
		this.#fetch = fetcher;
		this.#timeout = timeout;
	}

	/** (Re)load. Calling it again cancels the request in flight. `quiet` keeps the shown data while refreshing. */
	async run(quiet = false): Promise<void> {
		this.#controller?.abort();
		const controller = new AbortController();
		this.#controller = controller;
		const run = ++this.#run;
		if (!quiet || this.state.status !== 'ready') this.state = { status: 'loading' };
		const timer = setTimeout(() => controller.abort('timeout'), this.#timeout() ?? TIMEOUT_MS);
		try {
			// A source that can't be cancelled still has to give way to the timeout.
			const given = new Promise<never>((_, reject) => controller.signal.addEventListener('abort', () => reject(new DOMException('Aborted', 'AbortError'))));
			const data = await Promise.race([this.#fetch(controller.signal), given]);
			if (run === this.#run) this.state = { status: 'ready', data };
		} catch (e) {
			if (run !== this.#run) return; // replaced by a newer request
			if (controller.signal.aborted && controller.signal.reason === 'timeout') {
				this.state = { status: 'error', error: new DataError('unreachable', 'This took too long to load.') };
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

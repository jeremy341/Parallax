/** A small loader for one async read: loading, ready or error, with retry. Late answers from an older call are dropped. */

export type LoadState<T> =
  | { status: 'loading' }
  | { status: 'ready'; data: T }
  | { status: 'error'; message: string };

export function messageOf(reason: unknown): string {
  if (typeof reason === 'string' && reason) return reason;
  if (reason instanceof Error && reason.message) return reason.message;
  return 'Something went wrong. No further detail was given.';
}

export class Loader<T> {
  state = $state<LoadState<T>>({ status: 'loading' });
  #run = 0;
  #read: () => Promise<T>;

  constructor(read: () => Promise<T>) {
    this.#read = read;
  }

  /** Read again. Call it from `$effect` or from a retry button. */
  async load(): Promise<void> {
    const run = ++this.#run;
    this.state = { status: 'loading' };
    try {
      const data = await this.#read();
      if (run === this.#run) this.state = { status: 'ready', data };
    } catch (reason) {
      if (run === this.#run) this.state = { status: 'error', message: messageOf(reason) };
    }
  }

  /** Use a different read function (for example another date range), then read. */
  reload(read: () => Promise<T>): Promise<void> {
    this.#read = read;
    return this.load();
  }
}

// When to listen to /me/live, and when to read the dashboard again. No DOM or React here, so it can be tested.

/** At most one read in this long; anything that arrives sooner is read once, at the end of it. */
export const EVERY_MS = 15_000;
/** The first retry, doubling to the longest. A stream that ran and ended is retried from the start again. */
export const RETRY_MS = 5_000;
export const LONGEST_RETRY_MS = 5 * 60_000;

export const retryDelay = (failures: number) => Math.min(RETRY_MS * 2 ** failures, LONGEST_RETRY_MS);

export interface Stream {
  addEventListener(type: "snapshot" | "error", listener: () => void): void;
  close(): void;
}

export interface Timers {
  now(): number;
  set(run: () => void, ms: number): unknown;
  clear(timer: unknown): void;
}

/**
 * Keeps one stream open while `show(true)` was last said. The server sends a snapshot on every connect and after every
 * upload; each one means "read again". The very first is skipped when the page has just been read (`fresh`).
 */
export function liveFeed(open: () => Stream, read: () => void, timers: Timers, fresh = true) {
  let stream: Stream | undefined;
  let retry: unknown;
  let later: unknown;
  let failures = 0;
  let readAt = -Infinity;

  const ask = () => {
    if (later !== undefined) return;
    const wait = readAt + EVERY_MS - timers.now();
    const go = () => {
      later = undefined;
      readAt = timers.now();
      read();
    };
    if (wait <= 0) go();
    else later = timers.set(go, wait);
  };

  const close = () => {
    stream?.close();
    stream = undefined;
    timers.clear(retry);
    timers.clear(later);
    retry = later = undefined;
  };

  const connect = () => {
    const next = open();
    stream = next;
    next.addEventListener("snapshot", () => {
      if (stream !== next) return;
      failures = 0;
      if (fresh) fresh = false;
      else ask();
    });
    // The browser's own retry is every few seconds for as long as it takes; ours backs off.
    next.addEventListener("error", () => {
      if (stream !== next) return;
      next.close();
      stream = undefined;
      retry = timers.set(connect, retryDelay(failures++));
    });
  };

  return {
    show(visible: boolean) {
      if (!visible) {
        close();
        fresh = false;
      } else if (!stream) {
        timers.clear(retry);
        connect();
      }
    },
    stop: close,
  };
}

export async function withRequestTimeout<T>(
  request: (signal: AbortSignal) => Promise<T>,
  timeoutMs: number,
  timeoutMessage: string,
  parentSignal?: AbortSignal,
): Promise<T> {
  const timeoutController = new AbortController();
  const signal = parentSignal
    ? AbortSignal.any([parentSignal, timeoutController.signal])
    : timeoutController.signal;
  let timer: ReturnType<typeof setTimeout>;
  let removeParentAbortListener: (() => void) | undefined;
  const timeout = new Promise<never>((_, reject) => {
    timer = setTimeout(() => {
      timeoutController.abort();
      reject(new Error(timeoutMessage));
    }, timeoutMs);
  });
  const cancelled = parentSignal && new Promise<never>((_, reject) => {
    const abort = () => reject(new DOMException("The request was cancelled.", "AbortError"));
    if (parentSignal.aborted) abort();
    else {
      parentSignal.addEventListener("abort", abort, { once: true });
      removeParentAbortListener = () => parentSignal.removeEventListener("abort", abort);
    }
  });

  try {
    const pending = [Promise.resolve().then(() => request(signal)), timeout];
    if (cancelled) pending.push(cancelled);
    return await Promise.race(pending);
  } finally {
    clearTimeout(timer!);
    removeParentAbortListener?.();
  }
}

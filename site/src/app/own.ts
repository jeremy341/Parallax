// The person's own settings-like data: read it, change it, read it again.
import { useCallback, useEffect, useState } from "react";
import { isDemo } from "./api";
import { withRequestTimeout } from "./request-timeout";

/** `sample` is shown with `?demo=1`; without one the part is left out of the sample pages. */
export function useOwn<T>(path: string, sample?: () => T) {
  const [data, setData] = useState<T | null>(null);
  const [failed, setFailed] = useState(false);
  const [revision, setRevision] = useState(0);
  useEffect(() => {
    if (isDemo()) {
      if (sample) setData(sample());
      return;
    }
    const controller = new AbortController();
    let active = true;
    void withRequestTimeout(async signal => {
      const response = await fetch(path, { credentials: "same-origin", cache: "no-store", headers: { Accept: "application/json" }, signal });
      if (!response.ok) throw new Error();
      return await response.json() as T;
    }, 12_000, "timeout", controller.signal).then(
      next => { if (active) { setData(next); setFailed(false); } },
      () => { if (active) setFailed(true); },
    );
    return () => { active = false; controller.abort(); };
  }, [path, revision]);
  const reload = useCallback(() => setRevision(n => n + 1), []);
  return { data, failed, reload };
}

/** Sends a change. The error is the server's own sentence where it gave one. */
export async function change<T = unknown>(path: string, body: object, wait = 20_000): Promise<T> {
  if (isDemo()) throw new Error("Sample data. Nothing is saved.");
  return await withRequestTimeout(async signal => {
    const response = await fetch(path, {
      method: "POST", credentials: "same-origin", cache: "no-store", signal,
      headers: { Accept: "application/json", "Content-Type": "application/json" },
      body: JSON.stringify(body),
    });
    const answer = await response.json().catch(() => ({})) as { error?: string };
    if (!response.ok) throw new Error(answer.error ?? `The server answered ${response.status}.`);
    return answer as T;
  }, wait, "The server took too long to respond.");
}

export const said = (error: unknown) => error instanceof Error ? error.message : "That didn't work. Try again.";

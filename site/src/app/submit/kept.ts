// What a reviewer has typed and not sent, kept in this tab so that a reload does not lose it.
import { useEffect, useState } from "react";

const PREFIX = "parallax.review.";

export function useKept<T>(name: string, empty: T) {
  const key = PREFIX + name;
  const [value, setValue] = useState<T>(() => {
    try {
      return JSON.parse(sessionStorage.getItem(key) ?? "null") ?? empty;
    } catch {
      return empty;
    }
  });
  useEffect(() => {
    try {
      if (JSON.stringify(value) === JSON.stringify(empty)) sessionStorage.removeItem(key);
      else sessionStorage.setItem(key, JSON.stringify(value));
    } catch { /* Storage can be full or blocked; what was typed stays on the page. */ }
  }, [key, value]);
  return [value, setValue] as const;
}

/** Everything kept for one submission, of any version: it was sent, or the reviewer stopped. */
export function forget(submission: number) {
  try {
    for (const key of Object.keys(sessionStorage)) if (key.startsWith(`${PREFIX}${submission}.`)) sessionStorage.removeItem(key);
  } catch { /* Nothing was kept. */ }
}

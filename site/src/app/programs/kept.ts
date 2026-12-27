// What someone has typed and not sent, kept in this tab so that a reload does not lose it. Names start with the page
// and the account, so that another account in the same tab does not see it.
import { useEffect, useState } from "react";

const PREFIX = "parallax.kept.";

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

/** Drops what is kept under this name: it was sent, or thrown away. */
export function forget(name: string) {
  const key = PREFIX + name;
  try {
    for (const found of Object.keys(sessionStorage)) if (found === key || found.startsWith(`${key}.`)) sessionStorage.removeItem(found);
  } catch { /* Nothing was kept. */ }
}

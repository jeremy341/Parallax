// How much time can be approved once stretches are left out. The server works it out again and has the last word.
import type { Cut } from "../types";

export function unionSecs(spans: { start_ms: number; end_ms: number }[]): number {
  let total = 0;
  let end = -Infinity;
  for (const span of [...spans].sort((a, b) => a.start_ms - b.start_ms)) {
    total += Math.max(0, span.end_ms - Math.max(span.start_ms, end));
    end = Math.max(end, span.end_ms);
  }
  return Math.floor(total / 1000);
}

/** Whole minutes, rounded down: what the hours box shows, so that typing it back is never too much. */
export const wholeMinutes = (secs: number) => secs - (secs % 60);

/** Never above what was claimed, nor above the counted time outside what is left out. */
export function mostSecs(claimed: number, counted: number, cuts: Pick<Cut, "start_ms" | "end_ms">[]): number {
  return Math.max(0, Math.min(claimed, counted - unionSecs(cuts)));
}

/** "12h 30m", "12:30", "12.5" or "45m" as seconds; null when it is none of those. */
export function parseHours(text: string): number | null {
  const s = text.trim().toLowerCase().replace(",", ".");
  let m = s.match(/^(\d+)\s*:\s*([0-5]?\d)$/);
  if (m) return Number(m[1]) * 3600 + Number(m[2]) * 60;
  m = s.match(/^(\d+(?:\.\d+)?)\s*h?$/);
  if (m) return Math.floor(Number(m[1]) * 60 + 1e-6) * 60;
  m = s.match(/^(?:(\d+)\s*h)?\s*(?:(\d+)\s*m)?$/);
  if (m && (m[1] || m[2])) return Number(m[1] ?? 0) * 3600 + Number(m[2] ?? 0) * 60;
  return null;
}

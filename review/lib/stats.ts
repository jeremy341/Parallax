// The decisions chart's maths. Days are UTC, as the server counts them.
import type { Stats } from "./types";

export interface Bar { from: string; to: string; approved: number; changes: number; rejected: number }

const DAY = 86_400_000;
const dayOf = (ms: number) => new Date(ms).toISOString().slice(0, 10);
export const barTotal = (b: { approved: number; changes: number; rejected: number }) => b.approved + b.changes + b.rejected;

/**
 * One bar a day with the empty days kept, ending today. "All time" starts at the first decision,
 * and a span of more than 62 days is drawn a week a bar.
 */
export function chartBars(byDay: Stats["by_day"], days: number, now = Date.now()): Bar[] {
  const today = Math.floor(now / DAY);
  const known = byDay.map((d) => Math.floor(Date.parse(d.day) / DAY)).filter(Number.isFinite);
  const first = days ? today - days + 1 : Math.min(today, ...known);
  const span = today - first + 1;
  const step = span > 62 ? 7 : 1;
  const count = Math.ceil(span / step);
  const bars: Bar[] = Array.from({ length: count }, (_, i) => {
    const end = today - (count - 1 - i) * step;
    return { from: dayOf(Math.max(first, end - step + 1) * DAY), to: dayOf(end * DAY), approved: 0, changes: 0, rejected: 0 };
  });
  for (const d of byDay) {
    const bar = bars.find((b) => d.day >= b.from && d.day <= b.to);
    if (!bar) continue;
    bar.approved += d.approved;
    bar.changes += d.changes;
    bar.rejected += d.rejected;
  }
  return bars;
}

/** The top of the scale: a round number at or above the tallest bar. */
export function scaleTop(bars: Bar[]): number {
  const most = Math.max(0, ...bars.map(barTotal));
  for (let unit = 1; ; unit *= 10) {
    for (const n of [4, 6, 8, 10, 20]) if (most <= n * unit) return n * unit;
  }
}

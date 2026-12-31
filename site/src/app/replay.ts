// The sums behind the replay: what had been counted by a moment of the day. Times are seconds from the day's start.
export interface ReplaySpan { start_s: number; end_s: number; project: string; kind: string }
export interface ReplayDay { date: string; today: string; timezone: string; day_s: number; spans: ReplaySpan[] }

export function atMoment(spans: readonly ReplaySpan[], at: number) {
  const projects = new Map<string, number>();
  const kinds = new Map<string, number>();
  let total = 0;
  let now: ReplaySpan | undefined;
  for (const span of spans) {
    const secs = Math.min(span.end_s, at) - span.start_s;
    if (secs <= 0) continue;
    total += secs;
    projects.set(span.project, (projects.get(span.project) ?? 0) + secs);
    kinds.set(span.kind, (kinds.get(span.kind) ?? 0) + secs);
    if (at <= span.end_s) now = span;
  }
  return { projects, kinds, total, now };
}

/** Time elapsed since the day began, as a clock. On a day the clocks change it differs from the wall by the change. */
export function clock(seconds: number) {
  const minutes = Math.floor(seconds / 60);
  return `${String(Math.floor(minutes / 60)).padStart(2, "0")}:${String(minutes % 60).padStart(2, "0")}`;
}

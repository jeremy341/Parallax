// The sums behind a day's page: its stretches, and what had been counted by a moment of it. Times are seconds from the
// day's start.
export interface ReplaySpan { start_s: number; end_s: number; project: string; kind: string; computer: number }
export interface LanguageSpan { start_s: number; end_s: number; language: string }
export interface ReplayDay {
  date: string;
  today: string;
  timezone: string;
  day_start_ts: number;
  day_end_ts: number;
  /** The day's stored counted total, which an older upload may have without any times. */
  stored_s: number;
  computers: string[];
  spans: ReplaySpan[];
  /** What editor plugins reported, already cut to the counted time. */
  languages: LanguageSpan[];
  /** AI tool prompts, known only for the whole day and a project. */
  tools: { project: string; name: string; prompts: number }[];
}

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

/** A longer pause than this starts a new stretch. */
export const STRETCH_GAP_S = 300;

export interface Stretch {
  start_s: number;
  end_s: number;
  /** Counted, which is less than the time from start to end when there were short pauses. */
  seconds: number;
  project: string;
  computer: number;
  spans: ReplaySpan[];
}

/** Work on one project on one computer with no more than a short pause in it, in order. */
export function stretches(spans: readonly ReplaySpan[]): Stretch[] {
  const out: Stretch[] = [];
  for (const span of spans) {
    let last = out[out.length - 1];
    if (!last || last.project !== span.project || last.computer !== span.computer || span.start_s - last.end_s > STRETCH_GAP_S) {
      last = { start_s: span.start_s, end_s: span.end_s, seconds: 0, project: span.project, computer: span.computer, spans: [] };
      out.push(last);
    }
    last.end_s = span.end_s;
    last.seconds += span.end_s - span.start_s;
    last.spans.push(span);
  }
  return out;
}

export const secondsOf = (spans: readonly ReplaySpan[]) => spans.reduce((sum, s) => sum + s.end_s - s.start_s, 0);

/** Counted seconds of a day on each computer that has any, the longest first. */
export function byComputer(day: Pick<ReplayDay, "computers" | "spans">) {
  const seconds = new Map<number, number>();
  for (const s of day.spans) seconds.set(s.computer, (seconds.get(s.computer) ?? 0) + s.end_s - s.start_s);
  return [...seconds]
    .sort((a, b) => b[1] - a[1])
    .map(([computer, value]) => ({ key: String(computer), label: day.computers[computer] || "Unnamed computer", value }));
}

/** Seconds by language within these spans, which are in order. */
export function languagesIn(spans: readonly ReplaySpan[], languages: readonly LanguageSpan[]) {
  const out = new Map<string, number>();
  for (const piece of languages) {
    // The last span that starts at or before the piece.
    let low = 0;
    let high = spans.length;
    while (low < high) {
      const middle = (low + high) >> 1;
      if (spans[middle].start_s <= piece.start_s) low = middle + 1;
      else high = middle;
    }
    if (low && piece.start_s < spans[low - 1].end_s) out.set(piece.language, (out.get(piece.language) ?? 0) + piece.end_s - piece.start_s);
  }
  return out;
}

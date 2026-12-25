// All x-coordinates are elapsed hours since the account's local day started.
import type { ClassId, Period, TodayDetail, TodaySpan } from "./types";
import { countedClassId } from "./format.ts";

export const COUNTED_LANES = [
  { id: "interaction", label: "Observed interaction", description: "Counted by V10 only: keyboard or pointer input in an agent window or another foreground surface linked to the project. Not a typing-speed or attention measurement.", colour: "color-mix(in oklab, var(--accent) 100%, var(--card))" },
  { id: "docs", label: "Documentation", description: "Counted by V10 only: observed interaction in a recognized documentation window. Does not prove reading continuously.", colour: "color-mix(in oklab, var(--accent) 48%, var(--card))", optional: true },
  { id: "typing", label: "Writing prompts", description: "Estimated from the prompt's word count at 35 words a minute, in seconds with input before it was sent. V10 has no such estimate.", colour: "color-mix(in oklab, var(--accent) 56%, var(--card))", optional: true },
  { id: "reading", label: "Estimated reading or thinking", description: "An inferred interval, not measured attention: an agent reply at 230 words a minute plus time to think, or the time before you answered its question. V10 capped it at 20 to 60 seconds.", colour: "color-mix(in oklab, var(--accent) 66%, var(--card))" },
  { id: "bridge", label: "Short work pauses", description: "A gap of up to three minutes between two counted stretches of one project, with input on both sides. V10 joined up to 30 seconds.", colour: "color-mix(in oklab, var(--accent) 28%, var(--card))" },
  { id: "trip", label: "Trips", description: "A short visit to another window inside a joined gap.", colour: "color-mix(in oklab, var(--accent) 23%, var(--card))" },
  { id: "editing", label: "Editing", description: "Time in an editor window while you were present. While an agent works in the project, only the time around your own edits. V10 counted observed input and editor heartbeats.", colour: "color-mix(in oklab, var(--accent) 80%, var(--card))" },
  { id: "testing", label: "Testing", description: "Activity in a recognized testing window.", colour: "color-mix(in oklab, var(--accent) 34%, var(--card))" },
  { id: "terminal", label: "Terminal", description: "Activity in a terminal window.", colour: "color-mix(in oklab, var(--accent) 40%, var(--card))", optional: true },
  { id: "other", label: "Unclassified", description: "Counted time for which the server supplied no specific category.", colour: "var(--faint)", optional: true },
] as const satisfies readonly { id: ClassId; label: string; description: string; colour: string; optional?: boolean }[];

export const SIGNAL_LANES = [
  { id: "input", label: "Input", description: "Keyboard or mouse input, not extra counted time.", colour: "var(--dim)" },
  { id: "agent", label: "Agent runs", description: "Agent runtime, not added to counted time.", colour: "var(--hatch-fill)" },
  { id: "outside", label: "Input outside counted work", description: "Observed input outside the counted intervals. The available evidence did not place these seconds in counted work.", colour: "var(--neutral)" },
] as const;

type SignalId = (typeof SIGNAL_LANES)[number]["id"];
export type Windows = Record<ClassId, Period[]> & Record<SignalId, Period[] | undefined>;
export const INSPECTION_HOURS = 0.25;

export function activityDomain(periods: readonly Period[], hours: number, fullDay = false): [number, number] {
  if (fullDay || periods.length === 0) return [0, hours];
  let first = hours, last = 0;
  for (const period of periods) {
    if (!Number.isFinite(period.start_h) || !Number.isFinite(period.end_h) || period.end_h <= period.start_h) continue;
    first = Math.min(first, Math.max(0, period.start_h));
    last = Math.max(last, Math.min(hours, period.end_h));
  }
  if (first >= last) return [0, hours];
  const padding = Math.min(0.75, Math.max(INSPECTION_HOURS, (last - first) * 0.04));
  const start = Math.min(first - padding, (first + last) / 2 - 1);
  const end = Math.max(last + padding, (first + last) / 2 + 1);
  let lo = Math.max(0, Math.floor(start / INSPECTION_HOURS) * INSPECTION_HOURS);
  let hi = Math.min(hours, Math.ceil(end / INSPECTION_HOURS) * INSPECTION_HOURS);
  if (hi - lo < 2) {
    lo = Math.max(0, Math.min(lo, hi - 2));
    hi = Math.min(hours, Math.max(hi, lo + 2));
  }
  return [lo, hi];
}

export function activityTicks(start: number, end: number): number[] {
  const width = end - start;
  const interval = [0.25, 0.5, 1, 2, 3, 4, 6].find((step) => width / step <= 6) ?? 6;
  const ticks = [start];
  for (let tick = Math.ceil(start / interval) * interval; tick < end; tick += interval) {
    if (tick - start >= width / 8 && end - tick >= width / 8) ticks.push(tick);
  }
  ticks.push(end);
  return ticks;
}

export function mergePeriods(list: readonly Period[], start = 0, end = Infinity): Period[] {
  const sorted = list
    .filter((p) => Number.isFinite(p.start_h) && Number.isFinite(p.end_h))
    .map((p) => ({ start_h: Math.max(start, p.start_h), end_h: Math.min(end, p.end_h) }))
    .filter((p) => p.end_h > p.start_h)
    .sort((a, b) => a.start_h - b.start_h || a.end_h - b.end_h);
  const out: Period[] = [];
  for (const interval of sorted) {
    const last = out[out.length - 1];
    if (last && interval.start_h <= last.end_h) last.end_h = Math.max(last.end_h, interval.end_h);
    else out.push(interval);
  }
  return out;
}

export function overlapPeriods(a: readonly Period[], b: readonly Period[]): Period[] {
  const out: Period[] = [];
  let i = 0, j = 0;
  while (i < a.length && j < b.length) {
    const start_h = Math.max(a[i].start_h, b[j].start_h);
    const end_h = Math.min(a[i].end_h, b[j].end_h);
    if (end_h > start_h) out.push({ start_h, end_h });
    if (a[i].end_h <= b[j].end_h) i++;
    else j++;
  }
  return out;
}

export function secondsIn(periods: readonly Period[], start = 0, end = Infinity): number {
  return Math.round(periods.reduce((s, p) => s + Math.max(0, Math.min(end, p.end_h) - Math.max(start, p.start_h)), 0) * 3600);
}

function subtractPeriods(source: Period[], removed: Period[]): Period[] {
  const remainder: Period[] = [];
  let i = 0;
  for (const item of source) {
    let start = item.start_h;
    while (i < removed.length && removed[i].end_h <= start) i++;
    for (let j = i; j < removed.length && removed[j].start_h < item.end_h; j++) {
      if (removed[j].start_h > start) remainder.push({ start_h: start, end_h: removed[j].start_h });
      start = Math.max(start, removed[j].end_h);
      if (start >= item.end_h) break;
    }
    if (start < item.end_h) remainder.push({ start_h: start, end_h: item.end_h });
  }
  return remainder;
}

export function activityWindows(spans: TodaySpan[], day: number, input?: Period[], agent?: Period[], complete = false) {
  const perClass = Object.fromEntries(COUNTED_LANES.map(({ id }) => [
    id,
    mergePeriods(spans.filter((span) => countedClassId(span.class) === id), 0, day),
  ])) as Record<ClassId, Period[]>;
  const counted = mergePeriods(spans, 0, day);
  const measured = input === undefined ? undefined : mergePeriods(input, 0, day);
  const lanes: Windows = {
    ...perClass,
    input: measured,
    agent: agent === undefined ? undefined : mergePeriods(agent, 0, day),
    outside: complete && measured !== undefined ? subtractPeriods(measured, counted) : undefined,
  };
  return { lanes, overlap: lanes.agent === undefined ? undefined : overlapPeriods(counted, lanes.agent) };
}

export interface CreditBreakdown {
  rows: ((typeof COUNTED_LANES)[number] & { seconds: number })[];
  seconds: number;
  overlaps: boolean;
}

/** The API already carves overlapping devices into single-category counted periods. Do not chart a split
 * from an older response that still assigns two categories to the same second. */
export function countedBreakdown(spans: TodaySpan[], dayHours: number): CreditBreakdown {
  const exact = (periods: Period[]) => periods.reduce((total, p) => total + (p.end_h - p.start_h) * 3600, 0);
  const rows = COUNTED_LANES.flatMap((lane) => {
    const seconds = exact(mergePeriods(spans.filter((p) => countedClassId(p.class) === lane.id), 0, dayHours));
    return seconds > 0 ? [{ ...lane, seconds }] : [];
  });
  const seconds = rows.reduce((total, row) => total + row.seconds, 0);
  const union = exact(mergePeriods(spans, 0, dayHours));
  return { rows, seconds, overlaps: seconds - union > 0.01 };
}

export function activityClock(detail?: TodayDetail) {
  const start = detail?.day_start_ts;
  const end = detail?.day_end_ts;
  const elapsed = start !== undefined && end !== undefined ? (end - start) / 3600 : 24;
  const hours = Number.isFinite(elapsed) && elapsed >= 22 && elapsed <= 26 ? elapsed : 24;
  let wall: Intl.DateTimeFormat | undefined;
  let exact: Intl.DateTimeFormat | undefined;
  if (start !== undefined && Number.isFinite(start) && detail?.timezone) {
    try {
      const base = { timeZone: detail.timezone, hour: "2-digit", minute: "2-digit", hourCycle: "h23" } as const;
      wall = new Intl.DateTimeFormat("en-GB", base);
      exact = new Intl.DateTimeFormat("en-GB", { ...base, second: "2-digit", ...(hours !== 24 ? { timeZoneName: "shortOffset" } : {}) });
    } catch { /* Some older browsers don't know all IANA timezone names. */ }
  }
  const label = (hour: number, precise = false) => {
    if (wall && start !== undefined) {
      const step = precise ? 1 : 60;
      const t = Math.round((start + hour * 3600) / step) * step * 1000;
      const time = (precise ? exact ?? wall : wall).format(t);
      if (hour === hours && /^00:00/.test(time)) return time.replace(/^00/, "24");
      return time;
    }
    const seconds = precise ? Math.round(hour * 3600) : Math.round(hour * 60) * 60;
    const two = (n: number) => String(n).padStart(2, "0");
    return `${two(Math.floor(seconds / 3600))}:${two(Math.floor(seconds / 60) % 60)}${precise ? ":" + two(seconds % 60) : ""}`;
  };
  return { hours, label, timezone: wall ? detail?.timezone : undefined };
}

/** Presentation groups, not accounting rules. Never infer AI assistance from
 * simultaneous runtime, or add that runtime to a human-work total. */
export const TIMELINE_LANES = [
  { id: "human", label: "Human work", colour: "var(--you)" },
  { id: "assisted", label: "AI-assisted work", colour: "var(--counted)" },
  { id: "agent", label: "Agent runtime", colour: "var(--hatch-fill)" },
] as const;
const ASSISTED_CLASSES = new Set<ClassId>(["interaction", "typing", "reading"]);

export function timelineRows(windows: Windows, evidence = false) {
  const agent = { ...SIGNAL_LANES[1], counted: false };
  const counted = COUNTED_LANES.flatMap((kind) =>
    windows[kind.id].map((period) => ({
      period, kind: { ...kind, counted: true },
      row: ASSISTED_CLASSES.has(kind.id) ? "assisted" as const : "human" as const,
    })),
  );
  return [
    ...counted,
    ...(windows.agent ?? []).map((period) => ({ period, kind: agent, row: "agent" as const })),
    ...(evidence ? [SIGNAL_LANES[0], SIGNAL_LANES[2]].flatMap((kind) =>
      (windows[kind.id] ?? []).map((period) => ({ period, kind: { ...kind, counted: false }, row: kind.id })),
    ) : []),
  ].sort((a, b) => a.period.start_h - b.period.start_h || a.period.end_h - b.period.end_h);
}

type TimelineEntry = ReturnType<typeof timelineRows>[number];

export function timelineBlocks(entries: TimelineEntry[], start: number, end: number, plotPixels: number, exact = false) {
  // Only bridge gaps that read as a few pixels at this zoom, with a hard time
  // cap even on narrow screens. This affects drawing and inspection, not credit.
  const gap = plotPixels > 0 ? Math.min(5 / 60, 6 * (end - start) / plotPixels) : 0;
  const blocks: { row: TimelineEntry["row"]; key: string; members: TimelineEntry[];
    visibleStart: number; visibleEnd: number }[] = [];
  const lastByRow = new Map<TimelineEntry["row"], (typeof blocks)[number]>();
  for (const entry of entries) {
    const visibleStart = Math.max(start, entry.period.start_h);
    const visibleEnd = Math.min(end, entry.period.end_h);
    if (!(visibleEnd > visibleStart)) continue;
    const previous = lastByRow.get(entry.row);
    if (!exact && previous && visibleStart - previous.visibleEnd <= gap + 1e-10) {
      previous.visibleEnd = Math.max(previous.visibleEnd, visibleEnd);
      previous.members.push(entry);
    } else {
      const block = { row: entry.row, key: entry.kind.id + ":" + entry.period.start_h,
        members: [entry], visibleStart, visibleEnd };
      lastByRow.set(entry.row, block);
      blocks.push(block);
    }
  }
  return blocks.map(block => {
    const period = exact ? block.members[0].period : { start_h: block.visibleStart, end_h: block.visibleEnd };
    const reported = mergePeriods(block.members.map(member => member.period), period.start_h, period.end_h);
    return { ...block, period, reported, seconds: secondsIn(reported) };
  });
}

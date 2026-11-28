// All x-coordinates are elapsed hours since the account's local day started.
import type { Period, TodayDetail, TodaySpan } from "./types";

export const ACTIVITY_LANES = [
  { id: "prompt", label: "Prompt activity", description: "Estimated time from prompt submissions; not time spent drafting.", colour: "var(--magenta)" },
  { id: "edit", label: "Editing", description: "Counted editor activity.", colour: "var(--magenta)" },
  { id: "test", label: "Testing", description: "Counted activity in a recognized testing window.", colour: "var(--counted)" },
  { id: "other", label: "Other counted", description: "Reading replies, terminal use, joined gaps, and other counted time.", colour: "var(--counted)" },
  { id: "input", label: "Input", description: "Keyboard or mouse input, not extra counted time.", colour: "var(--magenta)" },
  { id: "agent", label: "Agent runs", description: "Agent runtime, not added to counted time.", colour: "var(--cyan)" },
] as const;

type LaneId = (typeof ACTIVITY_LANES)[number]["id"];
export type Windows = Record<LaneId, Period[] | undefined>;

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

export function activityWindows(spans: TodaySpan[], day: number, input?: Period[], agent?: Period[]) {
  const list = (filter: (span: TodaySpan) => boolean) => mergePeriods(spans.filter(filter), 0, day);
  const lanes: Windows = {
    prompt: list((p) => p.class === "typing"),
    edit: list((p) => p.class === "editing"),
    test: list((p) => p.class === "testing"),
    other: list((p) => p.class !== "typing" && p.class !== "editing" && p.class !== "testing"),
    input: input === undefined ? undefined : mergePeriods(input, 0, day),
    agent: agent === undefined ? undefined : mergePeriods(agent, 0, day),
  };
  const counted = mergePeriods(spans, 0, day);
  return { lanes, overlap: lanes.agent === undefined ? undefined : overlapPeriods(counted, lanes.agent) };
}

export function activityClock(detail?: TodayDetail) {
  const start = detail?.day_start_ts;
  const end = detail?.day_end_ts;
  const elapsed = start !== undefined && end !== undefined ? (end - start) / 3600 : 24;
  const hours = Number.isFinite(elapsed) && elapsed >= 22 && elapsed <= 26 ? elapsed : 24;
  let wall: Intl.DateTimeFormat | undefined;
  let zoned: Intl.DateTimeFormat | undefined;
  if (start !== undefined && Number.isFinite(start) && detail?.timezone) {
    try {
      const base = { timeZone: detail.timezone, hour: "2-digit", minute: "2-digit", hourCycle: "h23" } as const;
      wall = new Intl.DateTimeFormat("en-GB", base);
      if (hours !== 24) zoned = new Intl.DateTimeFormat("en-GB", { ...base, timeZoneName: "shortOffset" });
    } catch { /* Older browsers may not recognize every IANA timezone; display elapsed hours instead. */ }
  }
  const label = (hour: number, distinguish = false) => {
    if (wall && start !== undefined) {
      const t = Math.round((start + hour * 3600) / 60) * 60_000;
      const time = wall.format(t);
      if (hour === hours && time === "00:00") return "24:00";
      return (distinguish ? zoned : undefined)?.format(t) ?? time;
    }
    const min = Math.round(hour * 60);
    return `${String(Math.floor(min / 60)).padStart(2, "0")}:${String(min % 60).padStart(2, "0")}`;
  };
  return { hours, label, timezone: wall ? detail?.timezone : undefined };
}

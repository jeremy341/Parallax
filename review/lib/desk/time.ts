// Days and times in the participant's own time zone, so they match what the participant saw.
function zone(tz: string | null | undefined): string {
  try {
    new Intl.DateTimeFormat("en-GB", { timeZone: tz || "UTC" });
    return tz || "UTC";
  } catch {
    return "UTC";
  }
}

export function clock(ms: number, tz?: string | null): string {
  return new Date(ms).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit", timeZone: zone(tz) });
}

/** "2026-12-03", for grouping. */
const dayKey = (ms: number, tz?: string | null) => new Date(ms).toLocaleDateString("en-CA", { timeZone: zone(tz) });

export function dayLabel(day: string): string {
  const date = new Date(`${day}T12:00:00Z`);
  return Number.isNaN(date.getTime()) ? day : date.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short", timeZone: "UTC" });
}

export const stamp = (ms: number, tz?: string | null) => `${dayLabel(dayKey(ms, tz))}, ${clock(ms, tz)}`;

export function byDay<R>(rows: R[], at: (row: R) => number, tz?: string | null): [string, R[]][] {
  const days = new Map<string, R[]>();
  for (const row of rows) {
    const day = dayKey(at(row), tz);
    days.set(day, [...(days.get(day) ?? []), row]);
  }
  return [...days].sort(([a], [b]) => a.localeCompare(b));
}

/** Neighbouring lines that say the same thing, so it is said once above their times. */
export function sameText<T extends { text: string }>(list: T[]): { text: string; items: T[] }[] {
  const groups: { text: string; items: T[] }[] = [];
  for (const item of list) {
    const last = groups.at(-1);
    if (last?.text === item.text) last.items.push(item);
    else groups.push({ text: item.text, items: [item] });
  }
  return groups;
}

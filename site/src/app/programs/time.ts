// Times in one timezone: the submitter's for what they did, the reviewer's own otherwise.
export const localZone = Intl.DateTimeFormat().resolvedOptions().timeZone;

const format = (timezone: string, options: Intl.DateTimeFormatOptions) => {
  try {
    return new Intl.DateTimeFormat("en-GB", { ...options, timeZone: timezone });
  } catch {
    return new Intl.DateTimeFormat("en-GB", options);
  }
};

export const dayOf = (ms: number, timezone: string) => {
  const parts = format(timezone, { year: "numeric", month: "2-digit", day: "2-digit" }).formatToParts(ms);
  const get = (type: string) => parts.find((p) => p.type === type)!.value;
  return `${get("year")}-${get("month")}-${get("day")}`;
};
export const clock = (ms: number, timezone: string) => format(timezone, { hour: "2-digit", minute: "2-digit", hourCycle: "h23" }).format(ms);
export const date = (ms: number, timezone: string) => format(timezone, { day: "numeric", month: "short" }).format(ms);
export const dateTime = (ms: number, timezone: string) => `${date(ms, timezone)}, ${clock(ms, timezone)}`;
export const range = (start: number, end: number, timezone: string) =>
  `${dateTime(start, timezone)} – ${dayOf(start, timezone) === dayOf(end, timezone) ? clock(end, timezone) : dateTime(end, timezone)}`;
/** A calendar day like 2026-12-14, as "14 Dec". */
export const day = (iso: string) => date(Date.parse(`${iso}T12:00:00Z`), "UTC");
/** When a piece of evidence happened: its times, else its day, else nothing. */
export const when = (e: { day: string | null; start_ms: number | null; end_ms: number | null }, timezone: string) =>
  e.start_ms !== null && e.end_ms !== null && e.end_ms > e.start_ms ? range(e.start_ms, e.end_ms, timezone) : e.day ? day(e.day) : "";
export const waited = (since: number, now = Date.now()) => {
  const hours = Math.max(0, Math.floor((now - since) / 3_600_000));
  if (hours < 1) return "under an hour";
  if (hours < 48) return `${hours} h`;
  return `${Math.floor(hours / 24)} days`;
};

/** Stretches cut at midnight in one timezone, so that each day lists its own part. */
export function byDays<T extends { start_ms: number; end_ms: number }>(stretches: readonly T[], timezone: string): (T & { day: string })[] {
  return stretches.flatMap((s) => {
    const out: (T & { day: string })[] = [];
    const last = dayOf(s.end_ms - 1, timezone);
    let start = s.start_ms;
    let day = dayOf(start, timezone);
    while (day < last) {
      let low = start;
      let high = s.end_ms - 1;
      while (high - low > 1) {
        const middle = Math.floor((low + high) / 2);
        if (dayOf(middle, timezone) === day) low = middle;
        else high = middle;
      }
      out.push({ ...s, start_ms: start, end_ms: high, day });
      start = high;
      day = dayOf(start, timezone);
    }
    out.push({ ...s, start_ms: start, day });
    return out;
  });
}

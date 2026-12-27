// Times in one timezone: the person's own for participants, the submitter's for reviewers.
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
export const waited = (since: number, now = Date.now()) => {
  const hours = Math.max(0, Math.floor((now - since) / 3_600_000));
  if (hours < 1) return "under an hour";
  if (hours < 48) return `${hours} h`;
  return `${Math.floor(hours / 24)} days`;
};

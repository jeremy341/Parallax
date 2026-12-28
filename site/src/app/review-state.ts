// What one of a participant's reviews says about where it stands. Pure, so it can be tested.

export interface ReviewState {
  status: string;
  /** false: the program was removed. */
  connected?: boolean;
  appeal_until_ms?: number | null;
  appeal: { answered_ms: number | null } | null;
}

/** `label` is null when the status says it. `until` is set only while another look can still be asked for. */
export function reviewState(review: ReviewState, now = Date.now()) {
  // A held first opinion is not told to the participant: both read as in review.
  const undecided = review.status === "waiting" || review.status === "second_look";
  const closed = review.connected === false;
  const label = undecided && closed ? "Closed: you removed this program."
    : !closed && review.appeal && review.appeal.answered_ms === null ? "Appeal waiting"
    : undecided ? "In review" : null;
  const until = !closed && review.appeal_until_ms && review.appeal_until_ms > now ? review.appeal_until_ms : null;
  return { undecided, label, until };
}

const STATUS: Record<string, string> = { waiting: "Waiting", approved: "Approved", rejected: "Not accepted", changes: "Changes asked", withdrawn: "Withdrawn" };
/** A status the server may add later never shows raw. */
export const statusWord = (status: string): string => STATUS[status] ?? "Waiting";

/** What a ban that outlasts an approved appeal still has to say: its message, unless the answer above is it. */
export function banNote(program: string, review: { status: string; decision: { message: string } | null; ban?: { message: string } | null }) {
  const ban = review.ban;
  if (!ban) return null;
  return {
    message: ban.message && ban.message !== review.decision?.message ? ban.message : null,
    ask: review.status === "approved" ? `Ask ${program} about it.` : null,
  };
}

/** A program's ban on the person, with its end. It says nothing about the Parallax account. */
export const banLine = (program: string, ban: { until_ms: number | null }, timezone: string) =>
  `${program} has banned you from that program only, ${ban.until_ms === null ? "with no end date" : `until ${format(timezone, { day: "numeric", month: "short", year: "numeric" }).format(ban.until_ms)}`}.`;

// Times as a review shows them, in one time zone.
const format = (timezone: string, options: Intl.DateTimeFormatOptions) => {
  try {
    return new Intl.DateTimeFormat("en-GB", { ...options, timeZone: timezone });
  } catch {
    return new Intl.DateTimeFormat("en-GB", options);
  }
};
export const date = (ms: number, timezone: string) => format(timezone, { day: "numeric", month: "short" }).format(ms);
const clock = (ms: number, timezone: string) => format(timezone, { hour: "2-digit", minute: "2-digit", hourCycle: "h23" }).format(ms);
const dayOf = (ms: number, timezone: string) => format(timezone, { year: "numeric", month: "2-digit", day: "2-digit" }).format(ms);
export const range = (start: number, end: number, timezone: string) => {
  const to = dayOf(start, timezone) === dayOf(end, timezone) ? "" : `${date(end, timezone)}, `;
  return `${date(start, timezone)}, ${clock(start, timezone)} – ${to}${clock(end, timezone)}`;
};
/** When a piece of evidence happened: its times, else its day, else nothing. */
export const when = (e: { day: string | null; start_ms: number | null; end_ms: number | null }, timezone: string) =>
  e.start_ms !== null && e.end_ms !== null && e.end_ms > e.start_ms ? range(e.start_ms, e.end_ms, timezone)
    : e.day ? date(Date.parse(`${e.day}T12:00:00Z`), "UTC") : "";

// Words for the settings sections that give something outside the account a way in: webhooks and API tokens.
// Pure, so they can be tested.

export interface Endpoint {
  id: number;
  url: string;
  host: string;
  events: string[];
  created_at: string;
  disabled: boolean;
  disabled_reason: string | null;
  failure_streak: number;
  last_status: number | null;
  last_attempt_at: string | null;
}

export const EVENT_WORDS: Record<string, [string, string]> = {
  "day.summary": ["Daily summary", "Yesterday's date, counted time and agent runtime, sent after 06:00 in your time zone."],
  "device.connected": ["Computer connected", "A computer was linked to your account."],
  "device.retired": ["Computer signed out", "A computer was signed out to stay within the limit."],
};
export const eventName = (id: string) => EVENT_WORDS[id]?.[0] ?? id;

/** What happened last, in a sentence. `when` writes a timestamp. */
export function endpointState(e: Endpoint, when: (iso: string) => string): string {
  const answer = e.last_status === null ? "no answer" : `answer ${e.last_status}`;
  if (e.disabled) return `Switched off after repeated failures (last: ${answer}). Delete it and add it again.`;
  if (!e.last_attempt_at) return "Nothing sent yet.";
  if (e.failure_streak > 0) return `Failing: ${e.failure_streak} ${e.failure_streak === 1 ? "try" : "tries"} in a row. Last error: ${answer}, ${when(e.last_attempt_at)}.`;
  return `Working. Last sent ${when(e.last_attempt_at)} (${answer}).`;
}

/** A moment of the account log in the account's time zone. A staff review is only ever known by its day. */
export function logTime(at: number, action: string, timeZone: string): string {
  const date = new Date(at * 1000);
  const day = date.toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric", timeZone });
  return action === "review.view" ? day : `${day}, ${date.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit", timeZone })}`;
}

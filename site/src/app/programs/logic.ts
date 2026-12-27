// The rules of Parallax Review, kept pure so they can be tested (site/tests/programs.test.mjs).
// The server decides; these only say early what it will accept.
import type { Cut, Outcome, QueueRow, Reply, Show, Status } from "./types";

const STATUS: Record<Status, string> = {
  waiting: "Waiting",
  second_look: "Second look",
  approved: "Approved",
  rejected: "Not accepted",
  changes: "Changes asked",
  withdrawn: "Withdrawn",
};

export const statusWord = (status: string): string => STATUS[status as Status] ?? "Waiting";

export const OUTCOMES: readonly (readonly [Outcome, string])[] = [["approved", "Approve"], ["changes", "Ask for changes"], ["rejected", "Do not accept"]];
export const outcomeWord = (outcome: Outcome) => ({ approved: "Approved", changes: "Changes asked", rejected: "Not accepted" })[outcome];

const REASON_TEXT: Record<string, string> = {
  time_not_shown: "Some time is not shown by the record",
  already_counted: "Some time was counted elsewhere",
  other_work: "Some time was on other work",
  not_own_work: "Not the person's own work",
  outside_rules: "Outside the program's rules",
  demo_missing: "The demo is missing or does not work",
  repo_unreadable: "The repository cannot be read",
  readme_missing: "The README is missing",
  unfinished: "The project is not finished yet",
  wrong_dates: "The dates are not right",
  other: "Something else (say what in the message)",
};

const FEWER = ["time_not_shown", "already_counted", "other_work", "other"];
const CHANGES = ["demo_missing", "repo_unreadable", "readme_missing", "unfinished", "wrong_dates", "other"];
const REJECTED = ["time_not_shown", "not_own_work", "already_counted", "outside_rules", "other"];

export const reasonText = (code: string) => REASON_TEXT[code] ?? code.replaceAll("_", " ");

/** The reasons that may be given. An approval of everything claimed needs none. */
export function reasonCodes(outcome: Outcome, fewer: boolean): string[] {
  if (outcome === "changes") return CHANGES;
  if (outcome === "rejected") return REJECTED;
  return fewer ? FEWER : [];
}

/** Reasons for one stretch left out: the same words as for fewer hours. */
export const CUT_REASONS = FEWER;

/** Checks whose evidence is one long span (first to last), not counted stretches: leaving it out would take real work with it. */
const LONG_SPAN = ["no_long_break", "regular_prompts"];
export const canLeaveOut = (check: string) => !LONG_SPAN.includes(check);

/** Which list "Review next" takes from. */
export const nextList = (show: Show) => (show === "second_look" || show === "appeal" ? show : "waiting");

/** Why "Review next" found nothing, from the rows of the list it takes from. The server never lists your own. */
export function whyNothing(list: Show, rows: readonly Pick<QueueRow, "claim">[]): string {
  if (!rows.length) return "Nothing is free to review here.";
  if (rows.every((r) => r.claim && !r.claim.mine)) return "Someone else has each of these right now.";
  if (list === "second_look") return "These were decided by you; someone else has to confirm them.";
  if (list === "appeal") return "These were decided by you; someone else has to answer.";
  return "Nothing is free to review here.";
}

type Span = { start_ms: number; end_ms: number };

/** Overlapping stretches (two computers, or two cuts) count once. */
export function union(spans: readonly Span[]): Span[] {
  const sorted = spans.filter((s) => s.end_ms > s.start_ms).sort((a, b) => a.start_ms - b.start_ms);
  const out: Span[] = [];
  for (const s of sorted) {
    const last = out[out.length - 1];
    if (last && s.start_ms <= last.end_ms) last.end_ms = Math.max(last.end_ms, s.end_ms);
    else out.push({ start_ms: s.start_ms, end_ms: s.end_ms });
  }
  return out;
}

/** Counted milliseconds that fall inside the cuts. */
export function cutMs(stretches: readonly Span[], cuts: readonly Span[]): number {
  const counted = union(stretches);
  let ms = 0;
  for (const cut of union(cuts)) {
    for (const s of counted) ms += Math.max(0, Math.min(cut.end_ms, s.end_ms) - Math.max(cut.start_ms, s.start_ms));
  }
  return ms;
}

/**
 * The most that can be approved: at most the claim, and at most what was counted outside the cuts. As the server
 * works it out: subtract first, then drop the fraction once. With `more` stretches not listed, `counted` is all there is.
 */
export function approvableSecs(claimed: number, counted: number, stretches: readonly Span[], cuts: readonly Span[], more = 0): number {
  const ms = more ? counted * 1000 : union(stretches).reduce((sum, s) => sum + s.end_ms - s.start_ms, 0);
  return Math.max(0, Math.min(claimed, Math.floor((ms - cutMs(stretches, cuts)) / 1000)));
}

export interface Draft {
  outcome: Outcome | null;
  /** null: follow what the cuts leave. */
  approved_secs: number | null;
  cuts: Cut[];
  reasons: string[];
  checks: string[];
  message: string;
  note: string;
}

export const emptyDraft = (): Draft => ({ outcome: null, approved_secs: null, cuts: [], reasons: [], checks: [], message: "", note: "" });

/** The reasons that go with a decision. Stretches left out already say why there are fewer hours. */
export function givenReasons(draft: Draft, fewer: boolean): string[] {
  if (!draft.outcome) return [];
  const allowed = reasonCodes(draft.outcome, fewer);
  const from = draft.outcome === "approved" && draft.cuts.length ? draft.cuts.map((c) => c.reason) : draft.reasons;
  return [...new Set(from)].filter((r) => allowed.includes(r));
}

/** What is missing before the decision can be sent, in words. Empty when it can. */
export function missing(draft: Draft, claimed: number, most: number, connected = true): string[] {
  const out: string[] = [];
  const { outcome } = draft;
  if (!outcome) return ["Choose an outcome"];
  if (outcome === "approved" && !connected) return ["This can't be approved. Choose another outcome"];
  const hours = draft.approved_secs ?? most;
  const fewer = outcome === "approved" && hours < claimed;
  if (outcome === "approved") {
    if (hours <= 0) out.push("Approved time must be more than zero");
    else if (hours > most) out.push("Approved time is more than what is counted outside the cuts");
    if (draft.cuts.some((c) => !c.reason)) out.push("Give every stretch left out a reason");
  }
  const reasons = givenReasons(draft, fewer);
  if (reasonCodes(outcome, fewer).length && !reasons.length && !(outcome === "approved" && draft.cuts.length)) out.push("Choose at least one reason");
  if (!draft.message.trim() && (outcome !== "approved" || fewer)) out.push("Write a message to the participant");
  else if (!draft.message.trim() && (reasons.includes("other") || (outcome === "approved" && draft.cuts.some((c) => c.reason === "other")))) out.push("Say in the message what the other reason is");
  return out;
}

/** The body of a decision, without the session fields. Only what the outcome can carry is sent. */
export function decisionBody(draft: Draft & { outcome: Outcome }, claimed: number, most: number) {
  const approved = draft.outcome === "approved";
  const secs = Math.round(draft.approved_secs ?? most);
  return {
    outcome: draft.outcome,
    ...(approved ? { approved_secs: secs } : {}),
    cuts: approved ? draft.cuts.map(({ start_ms, end_ms, reason }) => ({ start_ms, end_ms, reason })) : [],
    reasons: givenReasons(draft, approved && secs < claimed),
    checks: draft.checks,
    message: draft.message.trim(),
    note: draft.note.trim(),
  };
}

/** Every calendar day from `from` to `to`, so that a day with nothing still has its place. */
export function daysBetween(from: string, to: string, most = 370): string[] {
  const out: string[] = [];
  const at = new Date(from + "T00:00:00Z");
  const end = new Date(to + "T00:00:00Z").getTime();
  while (at.getTime() <= end && out.length < most) {
    out.push(at.toISOString().slice(0, 10));
    at.setUTCDate(at.getUTCDate() + 1);
  }
  return out;
}

/** An address a participant typed, only if it is safe to make a link of. */
export function webLink(value: string | null | undefined): string | null {
  try {
    const url = new URL(value ?? "");
    return url.protocol === "https:" || url.protocol === "http:" ? url.href : null;
  } catch {
    return null;
  }
}

/** A saved reply goes under what is already written. */
export function insertReply(message: string, reply: Reply, most = 4000): string {
  const before = message.trimEnd();
  return (before ? `${before}\n\n${reply.text}` : reply.text).slice(0, most);
}

export type View = "queue" | "submission" | "team" | "settings" | "developers" | "new";
const VIEWS: readonly View[] = ["queue", "submission", "team", "settings", "developers", "new"];
export const SHOWS: readonly (readonly [Show, string])[] = [["waiting", "Waiting"], ["second_look", "Second look"], ["appeal", "Appeals"], ["mine", "Mine"], ["done", "Done"]];

export interface Route { program: string | null; view: View; id: number | null; invite: string | null; show: Show; q: string }

/** Everything /programs/ shows is named by its query. */
export function parseRoute(location: string): Route {
  const query = new URL(location, "http://parallax.local").searchParams;
  const id = Number(query.get("id"));
  const whole = Number.isSafeInteger(id) && id > 0 ? id : null;
  let view = VIEWS.find((v) => v === query.get("view")) ?? "queue";
  if (view === "submission" && !whole) view = "queue";
  return {
    program: query.get("program") || null,
    view,
    id: view === "submission" ? whole : null,
    invite: query.get("invite") || null,
    show: SHOWS.find(([s]) => s === query.get("show"))?.[0] ?? "waiting",
    q: query.get("q") ?? "",
  };
}

/** An address inside the tool, keeping the sample flag of the one it is made on. */
export function routeHref(location: string, to: Partial<Route>): string {
  const demo = new URL(location, "http://parallax.local").searchParams.get("demo");
  const query = new URLSearchParams();
  if (demo !== null) query.set("demo", demo || "1");
  if (to.invite) query.set("invite", to.invite);
  if (to.program) query.set("program", to.program);
  if (to.view && to.view !== "queue") query.set("view", to.view);
  if (to.id) query.set("id", String(to.id));
  if (to.show && to.show !== "waiting") query.set("show", to.show);
  if (to.q) query.set("q", to.q);
  const text = query.toString();
  return text ? `/programs/?${text}` : "/programs/";
}

export interface Key { key: string; ctrlKey?: boolean; metaKey?: boolean; altKey?: boolean; repeat?: boolean }
export type KeyAction = "confirm" | "next" | "keys" | "start" | "decision" | "cut" | "check-next" | "check-back" | Outcome;

const KEYS: Record<string, KeyAction> = { n: "next", "?": "keys", c: "start", d: "decision", x: "cut", j: "check-next", k: "check-back", "1": "approved", "2": "changes", "3": "rejected" };

/** What a key press means on the review pages. While typing, only Ctrl or Cmd with Enter does anything. */
export function keyAction(event: Key, typing: boolean): KeyAction | null {
  if (event.repeat) return null;
  if (event.ctrlKey || event.metaKey) return event.key === "Enter" ? "confirm" : null;
  if (event.altKey || typing) return null;
  return KEYS[event.key] ?? null;
}

/** Is the focus somewhere that takes text or its own letter keys? */
const TYPING = "textarea, select, [contenteditable], input:not([type=radio]):not([type=checkbox])";
export const isTyping = (target: EventTarget | null) => target instanceof Element && target.matches(TYPING);

export const SLUG_PATTERN = "[a-z0-9][a-z0-9\\-]{1,39}";

export const slugify = (name: string) =>
  name.normalize("NFKD").replace(/[\u0300-\u036f]/g, "").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+/, "").slice(0, 40).replace(/-+$/, "");

/** Why a return address would be refused, or null. The server decides; this says it early. */
export function addressProblem(value: string): string | null {
  let url: URL;
  try {
    url = new URL(value);
  } catch {
    return "Not a full address";
  }
  if (value.includes("?") || value.includes("#")) return "No ? or # allowed";
  const local = ["localhost", "127.0.0.1", "[::1]"].includes(url.hostname);
  if (url.protocol === "http:") return local ? null : "Use https. http only works on localhost";
  if (url.protocol !== "https:") return "Use https";
  return !local && (/^[\d.]+$/.test(url.hostname) || url.hostname.startsWith("[") || !url.hostname.includes(".")) ? "Use a domain name" : null;
}

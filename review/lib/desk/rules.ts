// What the viewer may do with one submission, what each verdict still needs, and what gets sent. The server enforces all of it.
import { hours } from "../format";
import type { DecisionForm, Outcome, Show, Workspace, You } from "../types";
import type { Draft, ReasonGroup } from "./draft";
import { mostSecs, parseHours, wholeMinutes } from "./hours";

export type Mode = "held" | "ban" | "preview" | "start" | "second" | "appeal" | "decide" | "closed";

/** `can` says nothing about these three; this follows the server's own rule, which still has the last word. */
export function alsoMay(w: Workspace, you: You) {
  const own = w.username === you.username;
  return { note: !own, pictures: !own, recheck: !own && you.can.review && w.connected && (w.status === "waiting" || w.status === "second_look") };
}

/** The list a submission belongs to, for previous and next when the address names none. */
export function ownList(w: Workspace, you: You): Show {
  if (you.role === "fraud") return "fraud";
  if (w.appeal) return "appeal";
  if (w.status === "waiting") return "waiting";
  if (w.status === "second_look") return you.can.final ? "second_look" : "waiting";
  if (w.status === "ban_proposed" || w.ban) return you.can.lead ? "ban_proposed" : "waiting";
  return "done";
}

/** Which panel the Review tab shows. Takes what `can` allows and narrows it: it never adds a right. */
export function reviewMode(w: Workspace): Mode {
  if (w.hold) return "held";
  if (w.can.ban_decide) return "ban";
  if (w.can.claim && w.claim && !w.claim.mine) return "preview";
  if (w.can.claim && !w.claim?.mine) return "start";
  if (w.can.second) return "second";
  if (w.can.decide) return w.appeal ? "appeal" : "decide";
  return "closed";
}

export const FEWER = ["time_not_shown", "already_counted", "other_work", "other"];
export const REASONS: Record<ReasonGroup, string[]> = {
  fewer: FEWER,
  changes: ["demo_missing", "repo_unreadable", "readme_missing", "unfinished", "wrong_dates", "other"],
  rejected: ["time_not_shown", "not_own_work", "already_counted", "outside_rules", "other"],
};
export const REASON_TEXT: Record<string, string> = {
  time_not_shown: "Time not shown by the record", already_counted: "Counted elsewhere", other_work: "Other work",
  not_own_work: "Not their own work", outside_rules: "Outside the program's rules", demo_missing: "Demo missing or broken",
  repo_unreadable: "Repository can't be read", readme_missing: "README missing", unfinished: "Not finished yet",
  wrong_dates: "Wrong dates", other: "Something else", banned: "Banned from this program",
};

export interface Need { name: "hours" | "cuts" | "reasons" | "message" | "note" | "days" | "fields"; label: string }

/** Hours the reviewer typed, or null when they left the box following the most that can be approved. */
function typedSecs(w: Workspace, d: Draft): number | null | "unreadable" {
  if (d.hours === null) return null;
  const typed = parseHours(d.hours);
  if (typed === null) return "unreadable";
  // Typing back the most, as the box shows it, is the same as leaving it alone.
  return typed === wholeMinutes(mostSecs(w.claimed_secs, w.counted_secs, d.cuts)) ? null : typed;
}

/** What would be approved; null when the box cannot be read. */
export function chosenSecs(w: Workspace, d: Draft): number | null {
  const typed = typedSecs(w, d);
  return typed === "unreadable" ? null : (typed ?? mostSecs(w.claimed_secs, w.counted_secs, d.cuts));
}

export const isFewer = (w: Workspace, d: Draft) => {
  const secs = chosenSecs(w, d);
  return d.cuts.length > 0 || (secs !== null && secs < w.claimed_secs);
};

export function missing(w: Workspace, d: Draft, outcome: Outcome): Need[] {
  const needs: Need[] = [];
  const add = (name: Need["name"], label: string) => needs.push({ name, label });
  const message = d.message.trim() !== "";
  if (outcome === "approved") {
    const secs = chosenSecs(w, d);
    const most = mostSecs(w.claimed_secs, w.counted_secs, d.cuts);
    if (d.cuts.some((c) => !c.reason)) add("cuts", "a reason for each stretch left out");
    if (secs === null) add("hours", "hours like 12h 30m");
    else if (secs < 1) add("hours", "more than zero hours");
    else if (secs > most) add("hours", `at most ${hours(wholeMinutes(most))}`);
    const unanswered = w.fields.filter((f) => f.required && (d.answers[f.id] === undefined || d.answers[f.id] === "" || d.answers[f.id] === false));
    for (const field of unanswered) add("fields", field.label);
    if (isFewer(w, d)) {
      const reasons = approveReasons(d);
      if (!reasons.length) add("reasons", "why fewer hours");
      if (!message) add("message", "a message to the participant");
    }
  } else if (outcome === "ban") {
    if (!message) add("message", "a message to the participant");
    if (!d.note.trim()) add("note", "an internal note");
    if (!d.forever && !/^[1-9]\d{0,3}$/.test(d.days.trim())) add("days", "how many days");
  } else {
    if (!d.reasons[outcome].length) add("reasons", "a reason");
    if (!message) add("message", "a message to the participant");
  }
  return needs;
}

const approveReasons = (d: Draft) => [...new Set([...d.reasons.fewer, ...d.cuts.map((c) => c.reason).filter(Boolean)])];

export function decisionForm(w: Workspace, d: Draft, outcome: Outcome, opened: DecisionForm["opened"]): DecisionForm {
  const approve = outcome === "approved";
  const fewer = approve && isFewer(w, d);
  const reasons = approve ? (fewer ? approveReasons(d) : []) : outcome === "ban" ? [] : d.reasons[outcome];
  const answers = Object.fromEntries(Object.entries(d.answers).filter(([id, v]) => v !== "" && w.fields.some((f) => f.id === id)));
  return {
    outcome,
    // No hours typed: the server approves the most it can, by its own count.
    ...(approve && typeof typedSecs(w, d) === "number" ? { approved_secs: chosenSecs(w, d)! } : {}),
    ...(outcome === "ban" ? { days: d.forever ? null : Number(d.days) } : {}),
    cuts: approve ? d.cuts : [],
    reasons,
    checks: d.checks.filter((id) => w.checks.some((c) => c.id === id)),
    message: d.message.trim(),
    note: d.note.trim(),
    version: w.version,
    answers,
    opened,
  };
}

/** What the server writes in the history when the usual second person did not exist. */
export const NO_SECOND = "No second reviewer in this program, so nobody confirmed this.";
export const NOBODY_UNINVOLVED = "Nobody uninvolved could answer this appeal, so someone who took part did.";

/** That line, while the decision it is about still stands. */
export function aloneLine(w: Workspace): string | null {
  if (!["approved", "rejected", "changes"].includes(w.status)) return null;
  return [...w.history].reverse().find((h) => h.text === NO_SECOND || h.text === NOBODY_UNINVOLVED)?.text ?? null;
}

/** Why nothing can be sent from the closed panel. */
export function closedWhy(w: Workspace, you: { username: string; role: string; markers: string[] }): string {
  if (w.username === you.username) return "This is your own submission, so someone else decides it.";
  if (w.status === "ban_proposed" || w.ban) return "A ban is proposed. A lead other than the proposer confirms or overturns it.";
  if (w.status === "withdrawn") return "The program took this one back.";
  if (you.role === "fraud") return "Your role is fraud reviews. Other decisions belong to reviewers.";
  if (you.markers.includes("no_review")) return "Your account is set to not review.";
  if (w.status === "second_look") return "Waiting for someone else to take a second look.";
  if (w.appeal) return "The appeal is answered by someone who had no part in this round.";
  if (w.status === "waiting") return "You can't decide this one.";
  return "This one is decided.";
}

export function errorText(code: string | null, fallback: string): string {
  if (code === "changed") return "This changed while you were reading. Reload to see the latest. Your draft is kept.";
  if (code === "held") return "This submission is on hold, so nothing can be decided right now.";
  if (code === "guidelines") return "Read the program's guidelines before you review.";
  if (code === "claimed") return "Someone else is reviewing this one now.";
  return fallback;
}

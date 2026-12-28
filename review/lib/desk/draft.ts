// What the reviewer has typed so far, kept in this browser for one submission and round until it is sent.
import type { Cut } from "../types";

export type ReasonGroup = "fewer" | "changes" | "rejected";

export interface Draft {
  /** null follows the most that can be approved. */
  hours: string | null;
  cuts: Cut[];
  reasons: Record<ReasonGroup, string[]>;
  checks: string[];
  answers: Record<string, string | number | boolean>;
  message: string;
  note: string;
  days: string;
  forever: boolean;
}

export const emptyDraft = (): Draft => ({
  hours: null, cuts: [], reasons: { fewer: [], changes: [], rejected: [] }, checks: [], answers: {}, message: "", note: "", days: "90", forever: false,
});

const PREFIX = "parallax-review-draft:";
/** By reviewer, so that another account on the same computer never reads it. */
export const draftKey = (username: string, program: string, id: number, round: number) => `${PREFIX}${username}:${program}:${id}:${round}`;

/** At sign-out: every draft this browser holds. */
export function clearDrafts(store: Pick<Storage, "length" | "key" | "removeItem">) {
  const keys = Array.from({ length: store.length }, (_, i) => store.key(i));
  for (const key of keys) if (key?.startsWith(PREFIX)) store.removeItem(key);
}

/** Whatever was stored, read as a draft. Anything that does not fit is left at its default. */
export function parseDraft(text: string | null): Draft {
  const draft = emptyDraft();
  if (!text) return draft;
  let raw: Record<string, unknown>;
  try {
    raw = JSON.parse(text) as Record<string, unknown>;
  } catch {
    return draft;
  }
  if (!raw || typeof raw !== "object") return draft;
  const strings = (v: unknown) => (Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : []);
  for (const key of ["message", "note", "days"] as const) if (typeof raw[key] === "string") draft[key] = raw[key];
  if (typeof raw.hours === "string") draft.hours = raw.hours;
  draft.forever = raw.forever === true;
  draft.checks = strings(raw.checks);
  const reasons = (raw.reasons ?? {}) as Record<string, unknown>;
  for (const group of ["fewer", "changes", "rejected"] as const) draft.reasons[group] = strings(reasons[group]);
  if (Array.isArray(raw.cuts)) {
    draft.cuts = raw.cuts.filter((c): c is Cut => !!c && typeof c.start_ms === "number" && typeof c.end_ms === "number" && typeof c.reason === "string");
  }
  if (raw.answers && typeof raw.answers === "object") draft.answers = raw.answers as Draft["answers"];
  return draft;
}

export const isEmpty = (draft: Draft) => JSON.stringify(draft) === JSON.stringify(emptyDraft());

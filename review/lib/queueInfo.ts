// What a list shows about a row beyond the row itself. The queue answer lacks it, so it is read from the submission.
import { REASON_TEXT } from "./desk/rules";
import type { Outcome, Show, Workspace } from "./types";

export interface RowInfo {
  by: string | null;
  at_ms: number | null;
  outcome: Outcome | null;
  secs: number | null;
  /** The reason a ban is proposed, or what a fraud reviewer or asker wrote. */
  text: string;
  days: number | null;
  score: number | null;
  appealed_ms: number | null;
}

const NONE: RowInfo = { by: null, at_ms: null, outcome: null, secs: null, text: "", days: null, score: null, appealed_ms: null };

/** The lists whose rows need their submission read. */
export const NEEDS_INFO: Show[] = ["done", "second_look", "appeal", "ban_proposed", "fraud"];

export function rowInfo(w: Workspace, show: Show): RowInfo {
  if (show === "ban_proposed") {
    const ban = w.ban;
    return ban ? { ...NONE, by: ban.by, at_ms: ban.at_ms, days: ban.days, text: ban.note || ban.message || REASON_TEXT.banned } : NONE;
  }
  if (show === "fraud") {
    const score = w.fraud?.scores.at(-1);
    if (score) return { ...NONE, by: score.by, at_ms: score.at_ms, score: score.score, text: score.note };
    const asked = w.fraud?.asked;
    return asked ? { ...NONE, by: asked.by, at_ms: asked.at_ms, text: asked.note } : NONE;
  }
  const d = show === "second_look" ? w.held : w.decision;
  return { ...NONE, by: d?.by ?? null, at_ms: d?.at_ms ?? null, outcome: d?.outcome ?? null, secs: d?.approved_secs ?? null, appealed_ms: w.appeal?.at_ms ?? null };
}

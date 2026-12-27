// An older server may leave fields out. Everything the page reads gets a harmless default here.
import type * as T from "../types";

const NO_CAN: T.Workspace["can"] = {
  claim: false, decide: false, second: false, reopen: false, hold: false, unhold: false,
  fraud_ask: false, fraud_score: false, ban_propose: false, ban_decide: false,
};

export function normalize(w: T.Workspace): T.Workspace {
  return {
    ...w,
    person: w.person ?? { username: w.username, name: w.name, timezone: null, joined_ms: null, computers: null },
    projects: w.projects ?? [], kinds: w.kinds ?? [], days: w.days ?? [], stretches: w.stretches ?? [], commits: w.commits ?? [],
    github: w.github ? { state: w.github.state, repos: w.github.repos ?? [] } : { state: "off", repos: [] },
    checks: (w.checks ?? []).map((c) => ({ ...c, evidence: c.evidence ?? [] })),
    clear: w.clear ?? [],
    proof: { on: w.proof?.on ?? false, requests: (w.proof?.requests ?? []).map((r) => ({ ...r, pictures: r.pictures ?? [] })) },
    others: w.others ?? [], notes: w.notes ?? [], history: w.history ?? [],
    replies: w.replies ?? [], my_replies: w.my_replies ?? [],
    fields: (w.fields ?? []).filter((f) => !f.archived),
    first_answers: w.first_answers ?? [],
    fraud: w.fraud ? { asked: w.fraud.asked ?? null, scores: w.fraud.scores ?? [] } : null,
    decision: w.decision ?? null, held: w.held ?? null, appeal: w.appeal ?? null, earlier: w.earlier ?? null,
    sent_back: w.sent_back ?? null, hold: w.hold ?? null, ban: w.ban ?? null, around: w.around ?? null,
    can: { ...NO_CAN, ...w.can },
  };
}

"use client";

// The first pass, and answering an appeal: hours, reasons, checks, the program's questions, the words and the verdicts.
import { useRef } from "react";
import { decide } from "@/lib/actions/review";
import { decisionForm, chosenSecs, FEWER, isFewer, missing, REASONS } from "@/lib/desk/rules";
import { mostSecs, unionSecs, wholeMinutes } from "@/lib/desk/hours";
import { appendReply, expandReply, slug } from "@/lib/desk/macros";
import { hours } from "@/lib/format";
import type { Field, Outcome } from "@/lib/types";
import { Button } from "../ui";
import { useDesk } from "./DeskState";
import { Chips } from "./parts";
import { Problem, useAct } from "../useAct";
import { VerdictBar, type Verdict } from "./VerdictBar";

function FieldInput({ field }: { field: Field }) {
  const { draft, set } = useDesk();
  const value = draft.answers[field.id];
  const put = (next: string | number | boolean) => set((d) => ({ answers: { ...d.answers, [field.id]: next } }));
  const label = <span>{field.label}{field.required && <span className="hc-muted"> (needed to approve)</span>}</span>;
  if (field.kind === "checkbox") {
    return (
      <label className="hc-check">
        <input type="checkbox" checked={value === true} onChange={(e) => put(e.target.checked)} />
        <span>{label}{field.help && <small className="dk-help">{field.help}</small>}</span>
      </label>
    );
  }
  return (
    <label className="hc-label">
      {label}
      {field.help && <small className="dk-help">{field.help}</small>}
      {field.kind === "select" ? (
        <select className="hc-select" value={String(value ?? "")} onChange={(e) => put(e.target.value)}>
          <option value="">Choose</option>
          {field.options.map((option) => <option key={option}>{option}</option>)}
        </select>
      ) : (
        <input className="hc-input" type={field.kind === "number" ? "number" : "text"} step="any" value={String(value ?? "")}
          onChange={(e) => put(field.kind === "number" && e.target.value !== "" ? Number(e.target.value) : e.target.value)} />
      )}
    </label>
  );
}

function Message() {
  const { w, draft, set } = useDesk();
  const box = useRef<HTMLTextAreaElement>(null);
  const replies = [...w.replies, ...w.my_replies];
  const change = (value: string, caret: number) => {
    const expanded = expandReply(value, caret, replies);
    set({ message: expanded?.value ?? value });
    if (expanded) requestAnimationFrame(() => box.current?.setSelectionRange(expanded.caret, expanded.caret));
  };
  return (
    <div className="flex flex-col gap-2">
      <label className="hc-label">
        Message to the participant
        <textarea ref={box} className="hc-textarea" rows={4} maxLength={4000} data-need="message" value={draft.message}
          onChange={(e) => change(e.target.value, e.target.selectionStart)} />
      </label>
      {replies.length > 0 && (
        <>
          <div className="dk-chips">
            {replies.map((reply, i) => (
              <button key={i} type="button" className="dk-chip" title={reply.text} onClick={() => set((d) => ({ message: appendReply(d.message, reply) }))}>
                /{slug(reply.name)}
              </button>
            ))}
          </div>
          <p className="dk-help">Type /name and a space, or press one. Needed unless you approve everything claimed.</p>
        </>
      )}
    </div>
  );
}

function BanDays() {
  const { draft, set, desk } = useDesk();
  return (
    <div className="flex flex-wrap items-center gap-3">
      <label className="flex items-center gap-2">
        Days
        <input className="hc-input w-20" inputMode="numeric" data-need="days" value={draft.days} disabled={draft.forever} onChange={(e) => set({ days: e.target.value })} />
      </label>
      <label className="hc-check"><input type="checkbox" checked={draft.forever} onChange={(e) => set({ forever: e.target.checked })} />No end</label>
      <p className="dk-help basis-full">Only from this program. A lead confirms it first. Press Propose ban again to send.</p>
      {desk.cover?.ban === false && <p className="dk-warn basis-full">It needs another lead to confirm it, and this program has none yet.</p>}
    </div>
  );
}

export function ReviewForm({ onSent }: { onSent: (text: string) => void }) {
  const { w, desk, unread, mode, draft, set, clear, opened } = useDesk();
  const act = useAct();
  const most = wholeMinutes(mostSecs(w.claimed_secs, w.counted_secs, draft.cuts));
  const secs = chosenSecs(w, draft);
  const fewer = isFewer(w, draft);
  const leftOut = unionSecs(draft.cuts);
  const fromCuts = draft.cuts.map((c) => c.reason);

  const send = (outcome: Outcome, said: string) => () =>
    act.run(() => decide(w.program.slug, w.id, { csrf: desk.csrf, ...decisionForm(w, draft, outcome, opened()) }), ({ status }) => {
      clear();
      onSent(status === "second_look" ? `${said} It now waits for a second look.` : said);
    });
  const reasons = (group: "changes" | "rejected") => (
    <Chips label="Why?" codes={REASONS[group]} chosen={draft.reasons[group]} onChange={(next) => set((d) => ({ reasons: { ...d.reasons, [group]: next } }))} />
  );

  const verdicts: Verdict[] = [
    { id: "approved", label: "Approve", missing: () => missing(w, draft, "approved"), send: send("approved", "Approval sent.") },
    { id: "changes", label: "Request changes", variant: "outline", step: reasons("changes"), missing: () => missing(w, draft, "changes"), send: send("changes", "Changes asked.") },
    { id: "rejected", label: "Do not accept", variant: "outline", step: reasons("rejected"), missing: () => missing(w, draft, "rejected"), send: send("rejected", "Not accepted.") },
  ];
  // The server would refuse an approval here, so it is not offered.
  if (!w.connected || (w.banned && mode !== "appeal")) verdicts.shift();
  if (w.can.ban_propose && mode === "decide") {
    verdicts.push({ id: "ban", label: "Propose ban", variant: "danger", step: <BanDays />, missing: () => missing(w, draft, "ban"), send: send("ban", "Ban proposed. A lead decides it.") });
  }

  return (
    <div className="dk-form" data-review-form>
      <div className="flex flex-col gap-1">
        <label className="hc-label">
          Hours to approve
          <span className="flex flex-wrap items-center gap-2 font-normal">
            <input className="hc-input dk-hours" data-need="hours" aria-label="Hours to approve" aria-describedby="dk-claimed" value={draft.hours ?? (most ? hours(most) : "0m")} onChange={(e) => set({ hours: e.target.value })} />
            <span id="dk-claimed" className="hc-muted">of {hours(w.claimed_secs)} claimed</span>
            {draft.hours !== null && <Button small variant="ghost" onClick={() => set({ hours: null })}>Use {hours(most)}</Button>}
          </span>
        </label>
        {leftOut > 0 && <p className="dk-warn">{hours(leftOut)} left out in {draft.cuts.length} {draft.cuts.length === 1 ? "stretch" : "stretches"}.</p>}
      </div>

      {draft.cuts.some((c) => !c.reason) && <p className="dk-warn" data-need="cuts" tabIndex={-1}>Choose a reason for each stretch under Time.</p>}
      {fewer && (
        <Chips label="Why fewer hours?" codes={FEWER} chosen={[...new Set([...draft.reasons.fewer, ...fromCuts])]}
          onChange={(next) => set((d) => ({ reasons: { ...d.reasons, fewer: next.filter((code) => !fromCuts.includes(code)) } }))} />
      )}

      {w.checks.length > 0 && (
        <fieldset className="flex flex-col gap-2">
          <legend className="dk-label">Checks you relied on</legend>
          {w.checks.map((check) => (
            <label key={check.id} className="hc-check">
              <input type="checkbox" checked={draft.checks.includes(check.id)}
                onChange={(e) => set((d) => ({ checks: e.target.checked ? [...d.checks, check.id] : d.checks.filter((id) => id !== check.id) }))} />
              {check.title}
            </label>
          ))}
          <p className="dk-help">The participant is told which ones you tick.</p>
        </fieldset>
      )}

      {w.fields.length > 0 && (
        <div className="flex flex-col gap-3" data-need="fields">
          {w.fields.map((field) => <FieldInput key={field.id} field={field} />)}
        </div>
      )}

      <Message />

      <label className="hc-label">
        Internal note
        <textarea className="hc-textarea dk-short" rows={2} maxLength={2000} data-need="note" value={draft.note} onChange={(e) => set({ note: e.target.value })} />
        <small className="dk-help">Only the program's team reads it.</small>
      </label>

      <Problem problem={act.problem} clear={act.clear} />
      <VerdictBar
        verdicts={verdicts}
        blocked={act.busy || unread}
        summary={secs !== null && secs > 0 ? `Approve gives ${hours(wholeMinutes(secs))} of ${hours(w.claimed_secs)}.` : null}
      />
    </div>
  );
}

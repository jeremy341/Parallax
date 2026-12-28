"use client";

// The second look: confirm the first opinion, or send it back with a note.
import { second } from "@/lib/actions/review";
import { useDesk } from "./DeskState";
import { DecisionView } from "./Decision";
import { Problem, useAct } from "../useAct";
import { VerdictBar } from "./VerdictBar";

export function FirstPass() {
  const { w, desk } = useDesk();
  if (!w.held) return null;
  return (
    <div className="dk-card">
      <h3 className="hc-heading mb-2">First pass</h3>
      <DecisionView names={desk.names} decision={w.held} claimed={w.claimed_secs} timezone={w.person.timezone} answers={w.held.answers ?? w.first_answers} />
    </div>
  );
}

export function SecondPass({ onSent }: { onSent: (text: string) => void }) {
  const { w, desk, unread, draft, set, clear } = useDesk();
  const act = useAct();
  const send = (agree: boolean) => () =>
    act.run(() => second(w.program.slug, w.id, { csrf: desk.csrf, agree, note: draft.note.trim(), version: w.version }), () => {
      clear();
      onSent(agree ? "Confirmed. The decision is out." : "Sent back to the first pass.");
    });
  return (
    <div className="dk-form" data-review-form>
      <label className="hc-label">
        Note
        <textarea className="hc-textarea" rows={3} maxLength={2000} data-need="note" value={draft.note} onChange={(e) => set({ note: e.target.value })} />
        <small className="dk-help">Needed to send it back. Only the program's team reads it.</small>
      </label>
      <Problem problem={act.problem} clear={act.clear} />
      <VerdictBar
        blocked={act.busy || unread}
        verdicts={[
          { id: "confirm", label: "Confirm", missing: () => [], send: send(true) },
          { id: "back", label: "Send back", variant: "outline", missing: () => (draft.note.trim() ? [] : [{ name: "note", label: "a note saying why" }]), send: send(false) },
        ]}
      />
    </div>
  );
}

"use client";

// A proposed ban, for a lead other than the proposer: overturn it, or confirm it.
import { ban } from "@/lib/actions/review";
import { date, who } from "@/lib/format";
import { useDesk } from "./DeskState";
import { Words } from "./parts";
import { Problem, useAct } from "../useAct";
import { VerdictBar } from "./VerdictBar";

export function Proposal() {
  const { w, desk } = useDesk();
  if (!w.ban) return null;
  return (
    <div className="dk-card" data-tone="danger">
      <h3 className="hc-heading">Proposed ban</h3>
      <p className="hc-muted text-sm">
        {w.ban.by ? `By ${who(w.ban.by, desk.names)}, ` : ""}{date(w.ban.at_ms)} · {w.ban.days ? `${w.ban.days} days` : "no end"} · this program only
      </p>
      <p className="dk-label">Message to the participant</p>
      <Words>{w.ban.message}</Words>
      <p className="dk-label">Internal note</p>
      <Words>{w.ban.note || "None."}</Words>
    </div>
  );
}

export function BanPass({ onSent }: { onSent: (text: string) => void }) {
  const { w, desk, unread, draft, set, clear } = useDesk();
  const act = useAct();
  const send = (confirm: boolean) => () =>
    act.run(() => ban(w.program.slug, w.id, { csrf: desk.csrf, confirm, note: draft.note.trim(), version: w.version }), () => {
      clear();
      onSent(confirm ? "Ban confirmed." : "Ban overturned. It waits for review again.");
    });
  const needNote = () => (draft.note.trim() ? [] : [{ name: "note" as const, label: "a note" }]);
  return (
    <div className="dk-form" data-review-form>
      <label className="hc-label">
        Your note
        <textarea className="hc-textarea" rows={3} maxLength={2000} data-need="note" value={draft.note} onChange={(e) => set({ note: e.target.value })} />
      </label>
      <Problem problem={act.problem} clear={act.clear} />
      <VerdictBar
        blocked={act.busy || unread}
        verdicts={[
          { id: "ban_overturn", label: "Overturn", missing: needNote, send: send(false) },
          { id: "ban_confirm", label: "Confirm ban", variant: "danger", missing: needNote, send: send(true) },
        ]}
      />
    </div>
  );
}

"use client";

// A person's opinion from 0 (nothing wrong) to 100 (the time is not real). No code sets or suggests it.
import { useState } from "react";
import { fraud } from "@/lib/actions/review";
import { date, who } from "@/lib/format";
import { Button } from "../ui";
import { useDesk } from "./DeskState";
import { Words } from "./parts";
import { Problem, useAct } from "../useAct";

export function FraudScores() {
  const { w, desk } = useDesk();
  if (!w.fraud?.asked && !w.fraud?.scores.length) return null;
  const { asked, scores } = w.fraud;
  return (
    <div className="dk-card">
      <h3 className="hc-heading">Fraud review</h3>
      {asked && (
        <div className="text-sm">
          <p className="hc-muted">Asked for{asked.by ? ` by ${who(asked.by, desk.names)}` : ""}, {date(asked.at_ms)}. An approval now waits for a second look.</p>
          <Words>{asked.note}</Words>
        </div>
      )}
      <ul className="flex flex-col gap-2 text-sm">
        {scores.map((s) => (
          <li key={s.at_ms}>
            <p><strong>{s.score} of 100</strong> <span className="hc-muted">{s.by ? `by ${who(s.by, desk.names)}, ` : ""}{date(s.at_ms)}, round {s.round}</span></p>
            <Words>{s.note}</Words>
          </li>
        ))}
      </ul>
    </div>
  );
}

export function ScoreForm() {
  const { w, desk } = useDesk();
  const act = useAct();
  const [score, setScore] = useState("");
  const [note, setNote] = useState("");
  const [said, setSaid] = useState("");
  const value = Number(score);
  const ready = /^\d{1,3}$/.test(score) && value <= 100 && note.trim() !== "";
  return (
    <form className="dk-card" onSubmit={(e) => {
      e.preventDefault();
      if (ready) act.run(() => fraud(w.program.slug, w.id, { csrf: desk.csrf, score: value, note: note.trim() }), () => { setScore(""); setNote(""); setSaid("Score saved."); });
    }}>
      <h3 className="hc-heading">Your fraud score</h3>
      <label className="flex flex-wrap items-center gap-2">
        <input className="hc-input w-20" inputMode="numeric" aria-label="Score from 0 to 100" value={score} onChange={(e) => setScore(e.target.value)} />
        <span className="hc-muted text-sm">0 nothing wrong, 100 the time is not real</span>
      </label>
      <label className="hc-label">
        Note
        <textarea className="hc-textarea dk-short" rows={2} maxLength={2000} value={note} onChange={(e) => setNote(e.target.value)} />
      </label>
      <div className="flex items-center gap-3">
        <Button type="submit" small variant="outline" disabled={!ready || act.busy}>Save score</Button>
        <span role="status" className="hc-muted text-sm">{said}</span>
      </div>
      <Problem problem={act.problem} clear={act.clear} />
    </form>
  );
}

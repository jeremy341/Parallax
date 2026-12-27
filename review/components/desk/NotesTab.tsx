"use client";

// The team's own notes. The participant and the program never see them.
import { useState } from "react";
import { note } from "@/lib/actions/review";
import { stamp } from "@/lib/desk/time";
import { who } from "@/lib/format";
import { Button } from "../ui";
import { alsoMay } from "@/lib/desk/rules";
import { useDesk } from "./DeskState";
import { Words } from "./parts";
import { Problem, useAct } from "../useAct";

export function NotesTab() {
  const { w, desk } = useDesk();
  const act = useAct();
  const [body, setBody] = useState("");
  return (
    <div className="flex flex-col gap-3">
      <p className="hc-muted text-sm">Only your team reads these.</p>
      {w.notes.length === 0 && <p className="text-sm">No notes yet.</p>}
      <ul className="dk-rows">
        {w.notes.map((n, i) => (
          <li key={i} className="py-2">
            <p className="hc-muted text-sm">{who(n.by, desk.names)} · {stamp(n.at_ms)} UTC</p>
            <Words>{n.text}</Words>
          </li>
        ))}
      </ul>
      {alsoMay(w, desk.you).note && (
        <form className="flex flex-col items-start gap-2" onSubmit={(e) => {
          e.preventDefault();
          if (body.trim()) act.run(() => note(w.program.slug, w.id, { csrf: desk.csrf, body: body.trim() }), () => setBody(""));
        }}>
          <textarea className="hc-textarea w-full" aria-label="New note" placeholder="Add a note" maxLength={2000} rows={3} value={body} onChange={(e) => setBody(e.target.value)} />
          <Button type="submit" small variant="outline" disabled={act.busy || !body.trim()}>Add note</Button>
          <Problem problem={act.problem} clear={act.clear} />
        </form>
      )}
    </div>
  );
}

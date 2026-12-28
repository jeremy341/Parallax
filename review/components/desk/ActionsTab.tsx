"use client";

// Everything that is not a verdict.
import { useState } from "react";
import { banDrop, fraud, hold, recheck, release, reopen, second, unhold } from "@/lib/actions/review";
import type { Result } from "@/lib/actions/run";
import { Button, EmptyState } from "../ui";
import { alsoMay } from "@/lib/desk/rules";
import { useDesk } from "./DeskState";
import { Problem, useAct } from "../useAct";

function Action({ title, help, button, field, run }: { title: string; help: string; button: string; field?: string; run: (text: string) => Promise<Result<unknown>> }) {
  const act = useAct();
  const [text, setText] = useState("");
  const [done, setDone] = useState(false);
  return (
    <form className="dk-action" onSubmit={(e) => {
      e.preventDefault();
      setDone(false);
      act.run(() => run(text.trim()), () => { setText(""); setDone(true); });
    }}>
      <h3 className="hc-heading">{title}</h3>
      <p className="hc-muted text-sm">{help}</p>
      {field && <textarea className="hc-textarea dk-short" aria-label={field} placeholder={field} required maxLength={2000} rows={2} value={text} onChange={(e) => setText(e.target.value)} />}
      <div className="flex items-center gap-3">
        <Button type="submit" small variant="outline" disabled={act.busy || (!!field && !text.trim())}>{button}</Button>
        <span role="status" className="hc-muted text-sm">{done ? "Done." : ""}</span>
      </div>
      <Problem problem={act.problem} clear={act.clear} />
    </form>
  );
}

export function ActionsTab() {
  const { w, desk } = useDesk();
  const [p, id, csrf] = [w.program.slug, w.id, desk.csrf];
  const mine = w.claim?.mine === true;
  const rerun = alsoMay(w, desk.you).recheck;
  const none = !(mine || w.can.hold || w.can.unhold || w.can.fraud_ask || w.can.second || w.can.reopen || w.can.ban_drop || rerun);
  if (none) return <EmptyState title="Nothing to do here" />;
  return (
    <div className="flex flex-col">
      {mine && <Action title="Give it back" help="Someone else can then take it." button="Stop reviewing" run={() => release(p, id, { csrf })} />}
      {w.can.ban_drop && <Action title="Take back your ban proposal" help={w.status === "withdrawn" ? "The proposal is dropped. The program has withdrawn the submission." : "The proposal is dropped and it waits for review again."} button="Take it back" run={() => banDrop(p, id, { csrf, version: w.version })} />}
      {w.can.hold && <Action title="Put on hold" help="Nothing can be decided until you or a lead release it. The participant is not told why." button="Hold" field="Why hold it (your team only)" run={(reason) => hold(p, id, { csrf, reason })} />}
      {w.can.unhold && <Action title="Release the hold" help="It goes back to normal review." button="Release hold" run={() => unhold(p, id, { csrf })} />}
      {w.can.fraud_ask && <Action title="Ask for a fraud review" help="Someone who does fraud reviews scores it. An approval given meanwhile waits for a second look." button="Ask" field="What looks wrong" run={(note) => fraud(p, id, { csrf, ask: true, note })} />}
      {w.can.second && <Action title="Send back to first pass" help="It waits for review again, with your note on top." button="Send back" field="Why it goes back" run={(note) => second(p, id, { csrf, agree: false, note, version: w.version })} />}
      {w.can.reopen && <Action title="Reopen" help="Takes the decision back and tells the program. It waits for review again." button="Reopen" field="Why reopen it" run={(reason) => reopen(p, id, { csrf, reason })} />}
      {rerun && <Action title="Run the checks again" help="Reads the record and GitHub again." button="Recheck" run={() => recheck(p, id, { csrf })} />}
    </div>
  );
}

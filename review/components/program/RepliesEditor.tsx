"use client";

// One list of saved replies, the program's or your own.
import { useState } from "react";
import type { Result } from "@/lib/actions/run";
import { MOST_REPLIES, repliesProblem, slug as typed } from "@/lib/desk/macros";
import type { Reply } from "@/lib/types";
import { Button, Callout, Card } from "../ui";
import { Problem, useAct } from "../useAct";

export function RepliesEditor({ title, hint, initial, save }: { title: string; hint: string; initial: Reply[]; save: (replies: Reply[]) => Promise<Result<unknown>> }) {
  const act = useAct();
  const [list, setList] = useState(initial);
  const [changed, setChanged] = useState(false);
  const [said, setSaid] = useState("");
  const update = (next: Reply[]) => {
    setList(next);
    setChanged(true);
    setSaid("");
  };
  const set = (i: number, change: Partial<Reply>) => update(list.map((r, at) => (at === i ? { ...r, ...change } : r)));
  const problem = repliesProblem(list);
  return (
    <Card>
      <form className="flex flex-col gap-3" onSubmit={(e) => {
        e.preventDefault();
        if (!problem) act.run(() => save(list.map((r) => ({ name: r.name.trim(), text: r.text.trim() }))), () => { setChanged(false); setSaid("Saved."); });
      }}>
        <div>
          <h2 className="hc-heading">{title}</h2>
          <p className="hc-muted text-sm">{hint}</p>
        </div>
        {list.length === 0 && <p className="text-sm">None yet.</p>}
        <ul className="rv-list">
          {list.map((r, i) => (
            <li key={i}>
              <div className="flex flex-col gap-2">
                <label className="hc-label">Name<input className="hc-input" maxLength={40} value={r.name} onChange={(e) => set(i, { name: e.target.value })} /></label>
                <label className="hc-label">Text<textarea className="hc-textarea" rows={3} maxLength={2000} value={r.text} onChange={(e) => set(i, { text: e.target.value })} /></label>
                <div className="rv-actions">
                  <span className="hc-muted mr-auto text-xs">{r.name.trim() && `Type /${typed(r.name)} and a space`}</span>
                  <Button small variant="ghost" aria-label={`Remove reply ${r.name || i + 1}`} onClick={() => update(list.filter((_, at) => at !== i))}>Remove</Button>
                </div>
              </div>
            </li>
          ))}
        </ul>
        {changed && problem && <Callout tone="warning">{problem}</Callout>}
        <Problem problem={act.problem} clear={act.clear} />
        <div className="rv-actions">
          <Button variant="outline" disabled={list.length >= MOST_REPLIES} onClick={() => update([...list, { name: "", text: "" }])}>Add a reply</Button>
          <Button type="submit" disabled={act.busy || !changed || !!problem}>Save</Button>
          <span role="status" className="hc-muted text-sm">{said || (changed ? "Not saved yet." : "")}</span>
        </div>
      </form>
    </Card>
  );
}

"use client";

// Where people may be sent back to after allowing the program.
import { useState } from "react";
import { saveAddresses } from "@/lib/actions/developers";
import { addressesProblem } from "@/lib/developers";
import type { Developers } from "@/lib/types";
import { Confirm } from "../../Confirm";
import { Button, Callout, Card } from "../../ui";
import { Problem, useAct } from "../../useAct";

export function Addresses({ slug, csrf, data }: { slug: string; csrf: string; data: Developers }) {
  const act = useAct();
  const [text, setText] = useState(data.addresses.join("\n"));
  const [said, setSaid] = useState("");
  const addresses = text.split("\n").map((a) => a.trim()).filter(Boolean);
  const problem = addressesProblem(addresses);
  const gone = data.addresses.filter((a) => !addresses.includes(a));
  const save = () => act.run(() => saveAddresses(slug, { csrf, addresses }), ({ disconnected }) => {
    setText(addresses.join("\n"));
    setSaid(disconnected ? `Saved. ${disconnected} ${disconnected === 1 ? "connection was" : "connections were"} ended.` : "Saved.");
  });
  return (
    <Card>
      <form className="rv-form" onSubmit={(e) => {
        e.preventDefault();
        if (!problem && !gone.length) save();
      }}>
        <label className="hc-label">
          Return addresses, one on each line, up to five
          <textarea className="hc-textarea hc-mono" rows={3} spellCheck={false} placeholder="https://your-program.example/callback" value={text} onChange={(e) => { setText(e.target.value); setSaid(""); }} />
          <span className="hc-muted text-xs font-normal">Matched character for character. Removing one can end connections made with it.</span>
        </label>
        {problem && <Callout tone="warning">{problem}</Callout>}
        <Problem problem={act.problem} clear={act.clear} />
        <div className="rv-actions">
          {gone.length && !problem
            ? <Confirm label="Save addresses" variant="primary" small={false} title={`Remove ${gone.length === 1 ? "an address" : "addresses"}?`} ask={`${gone.join(" and ")} will be removed. People who connected through ${gone.length === 1 ? "it" : "them"} are disconnected.`} yes="Remove and save" disabled={act.busy} onYes={save} />
            : <Button type="submit" disabled={act.busy || !!problem}>Save addresses</Button>}
          <span role="status" className="hc-muted text-sm">{said}</span>
        </div>
      </form>
    </Card>
  );
}

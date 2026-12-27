"use client";

// Keys the program's server uses to read hours and submissions.
import { useState } from "react";
import { newKey, revokeKey } from "@/lib/actions/developers";
import { date } from "@/lib/format";
import { stamp } from "@/lib/desk/time";
import type { Developers } from "@/lib/types";
import { Confirm } from "../../Confirm";
import { Once } from "../../Copy";
import { Button, Card } from "../../ui";
import { Problem, useAct } from "../../useAct";

export function Keys({ slug, csrf, data }: { slug: string; csrf: string; data: Developers }) {
  const act = useAct();
  const [name, setName] = useState("");
  const [key, setKey] = useState("");
  return (
    <Card className="flex flex-col gap-3">
      <div>
        <h2 className="hc-heading">Keys</h2>
        <p className="hc-muted text-sm">For your server: hours and submissions.</p>
      </div>
      {data.keys.length > 0 && (
        <ul className="rv-list">
          {data.keys.map((k) => (
            <li key={k.prefix}>
              <div><code className="hc-mono">{k.prefix}…</code> {k.name}<span className="rv-sub">Made {date(k.created_ms)} · {k.last_used_ms === null ? "never used" : `last used ${stamp(k.last_used_ms)} UTC`}</span></div>
              <Confirm label="Revoke" name={`Revoke key ${k.name}`} title="Revoke this key?" ask={`Requests with "${k.name}" stop working at once.`} variant="danger" disabled={act.busy} onYes={() => act.run(() => revokeKey(slug, { csrf, prefix: k.prefix }))} />
            </li>
          ))}
        </ul>
      )}
      <form className="rv-row" onSubmit={(e) => {
        e.preventDefault();
        if (name.trim()) act.run(() => newKey(slug, { csrf, name: name.trim() }), (made) => { setKey(made.key); setName(""); });
      }}>
        <label className="hc-label rv-grow">Name of a new key<input className="hc-input" required maxLength={80} value={name} onChange={(e) => setName(e.target.value)} /></label>
        <Button type="submit" disabled={act.busy || !name.trim()}>Make key</Button>
      </form>
      {key && <Once title="Program key." value={key} onDone={() => setKey("")} />}
      <Problem problem={act.problem} clear={act.clear} />
    </Card>
  );
}

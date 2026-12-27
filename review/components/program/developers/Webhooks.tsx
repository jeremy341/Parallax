"use client";

// Addresses that are told what happens, and what was sent to them.
import { useState } from "react";
import { deleteWebhook, newWebhook, resendDelivery, testWebhook } from "@/lib/actions/developers";
import { stamp } from "@/lib/desk/time";
import { MOST_WEBHOOKS } from "@/lib/developers";
import type { Developers } from "@/lib/types";
import { Confirm } from "../../Confirm";
import { Once } from "../../Copy";
import { Badge, Button, Card, EmptyState, Table, type Tone } from "../../ui";
import { Problem, useAct } from "../../useAct";

export function Webhooks({ slug, csrf, data }: { slug: string; csrf: string; data: Developers }) {
  const act = useAct();
  const [url, setUrl] = useState("");
  const [secret, setSecret] = useState("");
  const [said, setSaid] = useState("");
  return (
    <Card className="flex flex-col gap-3">
      <div>
        <h2 className="hc-heading">Webhooks</h2>
        <p className="hc-muted text-sm">Up to three. Each gets every event.</p>
      </div>
      {data.webhooks.length > 0 && (
        <ul className="rv-list">
          {data.webhooks.map((w) => (
            <li key={w.id}>
              <div>
                <code className="hc-mono">{w.url}</code>
                <span className="rv-sub">{w.last_attempt_ms === null ? "Nothing sent yet" : `Last ${stamp(w.last_attempt_ms)} UTC: ${w.last_status ?? "no answer"}`}</span>
                {w.off_reason && <Badge tone="danger">Switched off: {w.off_reason}</Badge>}
              </div>
              <div className="rv-actions">
                <Button small variant="outline" disabled={act.busy || w.off_reason !== null} aria-label={`Test ${w.url}`} onClick={() => { setSaid(""); act.run(() => testWebhook(slug, { csrf, id: w.id }), () => setSaid("Test sent. It shows in the deliveries.")); }}>Test</Button>
                <Confirm label="Delete" name={`Delete ${w.url}`} title="Delete this webhook?" ask={`Nothing more is sent to ${w.url}.`} variant="danger" disabled={act.busy} onYes={() => act.run(() => deleteWebhook(slug, { csrf, id: w.id }))} />
              </div>
            </li>
          ))}
        </ul>
      )}
      <span role="status" className="hc-muted text-sm">{said}</span>
      {data.webhooks.length < MOST_WEBHOOKS && (
        <form className="rv-row" onSubmit={(e) => {
          e.preventDefault();
          if (url.trim()) act.run(() => newWebhook(slug, { csrf, url: url.trim() }), (made) => { setSecret(made.secret); setUrl(""); });
        }}>
          <label className="hc-label rv-grow">New webhook address<input className="hc-input" type="url" required maxLength={500} placeholder="https://your-program.example/parallax" value={url} onChange={(e) => setUrl(e.target.value)} /></label>
          <Button type="submit" disabled={act.busy || !url.trim()}>Add webhook</Button>
        </form>
      )}
      {secret && <Once title="Signing secret for this webhook." value={secret} onDone={() => setSecret("")} />}
      <Problem problem={act.problem} clear={act.clear} />
    </Card>
  );
}

const STATE: Record<Developers["deliveries"][number]["state"], [string, Tone]> = {
  pending: ["Waiting", "neutral"], sent: ["Sent", "success"], failed: ["Failed", "danger"], dropped: ["Dropped", "danger"],
};

export function Deliveries({ slug, csrf, data }: { slug: string; csrf: string; data: Developers }) {
  const act = useAct();
  return (
    <Card flush>
      <div className="px-4 pt-4 pb-1">
        <h2 className="hc-heading">Recent deliveries</h2>
        <p className="hc-muted text-sm">Kept for seven days.</p>
        <Problem problem={act.problem} clear={act.clear} />
      </div>
      {data.deliveries.length === 0 ? <EmptyState title="Nothing sent yet." /> : (
        <div className="rv-stack">
          <Table headers={["Event", "When", "Result", ""]}>
            {data.deliveries.map((d) => {
              const [label, tone] = STATE[d.state] ?? [d.state, "neutral"];
              return (
                <tr key={d.id}>
                  <td><code className="hc-mono">{d.event}</code>{d.submission_id !== null && <div className="hc-muted text-xs">Submission #{d.submission_id}</div>}</td>
                  <td data-label="When" className="whitespace-nowrap">{stamp(d.created_ms)} UTC</td>
                  <td data-label="Result">
                    <Badge tone={tone}>{label}</Badge>
                    <span className="hc-muted text-xs"> {d.last_status !== null && `Answer ${d.last_status}`}{d.attempts > 1 && `, ${d.attempts} attempts`}</span>
                    {d.last_error && <div className="hc-muted text-xs">{d.last_error}</div>}
                  </td>
                  <td><Button small variant="outline" disabled={act.busy || d.state === "pending"} aria-label={`Send ${d.event} again`} onClick={() => act.run(() => resendDelivery(slug, { csrf, id: d.id }))}>Send again</Button></td>
                </tr>
              );
            })}
          </Table>
        </div>
      )}
    </Card>
  );
}

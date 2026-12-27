"use client";

// The client id and secret, and the link that sends a participant to allow the program.
import { useState, useSyncExternalStore } from "react";
import { newSecret } from "@/lib/actions/developers";
import { authorizeLink } from "@/lib/developers";
import type { Developers } from "@/lib/types";
import { Confirm } from "../../Confirm";
import { CopyButton, Once } from "../../Copy";
import { Button, Card } from "../../ui";
import { Problem, useAct } from "../../useAct";

const noChange = () => () => {};

export function Client({ slug, csrf, data }: { slug: string; csrf: string; data: Developers }) {
  const act = useAct();
  const [secret, setSecret] = useState("");
  // The desk is served on the server's own address.
  const origin = useSyncExternalStore(noChange, () => window.location.origin, () => "https://parallax.dino.icu");
  const make = () => act.run(() => newSecret(slug, { csrf }), (made) => setSecret(made.client_secret));
  const link = authorizeLink(origin, data.client_id, data.addresses[0]);
  return (
    <Card className="flex flex-col gap-3">
      <h2 className="hc-heading">Client</h2>
      <div className="rv-actions">
        <span className="hc-muted">Client id</span>
        <code className="hc-mono">{data.client_id}</code>
        <CopyButton value={data.client_id} />
      </div>
      <div className="rv-actions">
        <span className="hc-muted">Client secret</span>
        {data.has_secret
          ? <Confirm label="Make a new secret" title="Make a new secret?" ask="The old one stops working at once." variant="danger" yes="Make it" disabled={act.busy} onYes={make} />
          : <Button small disabled={act.busy} onClick={make}>Make a secret</Button>}
      </div>
      {secret && <Once title="Client secret. Keep it on your server." value={secret} onDone={() => setSecret("")} />}
      <Problem problem={act.problem} clear={act.clear} />
      <div className="flex flex-col gap-2">
        <span className="hc-muted">Authorize link</span>
        <code className="rv-code">{link}</code>
        <div className="rv-actions"><CopyButton value={link} /><span className="hc-muted text-sm">Use a new random <code>state</code> every time.</span></div>
      </div>
    </Card>
  );
}

"use client";

// Pictures the server asked for at minutes nobody chose. A person says whether they show the work.
import { useState } from "react";
import { proof } from "@/lib/actions/review";
import { clock, stamp } from "@/lib/desk/time";
import { hours } from "@/lib/format";
import type { Workspace } from "@/lib/types";
import { Badge, Button, EmptyState, type Tone } from "../ui";
import { alsoMay } from "@/lib/desk/rules";
import { useDesk } from "./DeskState";
import { Problem, useAct } from "../useAct";

const STATUS: Record<string, [string, Tone]> = {
  ok: ["Matches", "success"], not_ok: ["Does not match", "danger"], sent: ["To answer", "accent"], waiting: ["Waiting for pictures", "neutral"], missed: ["Missed", "warning"],
};

function Request({ request, src }: { request: Workspace["proof"]["requests"][number]; src: string }) {
  const { w, desk } = useDesk();
  const act = useAct();
  const [note, setNote] = useState(request.note ?? "");
  const tz = w.person.timezone;
  const [label, tone] = STATUS[request.status] ?? [request.status, "neutral"];
  const answer = (decision: "ok" | "not_ok") => act.run(() => proof(w.program.slug, w.id, request.id, { csrf: desk.csrf, decision, note: note.trim() }));
  return (
    <li className="flex flex-col gap-2">
      <p className="flex flex-wrap items-center gap-2">
        <Badge tone={tone}>{label}</Badge>
        <strong>{stamp(request.start_ms, tz)} to {clock(request.end_ms, tz)}</strong>
        <span className="hc-muted">{request.why} · covers {hours(request.covered_secs)}</span>
      </p>
      {request.pictures.length > 0 ? (
        <div className="dk-pictures">
          {request.pictures.map((at) => (
            <a key={at} href={`${src}/${request.id}/${at}`} target="_blank" rel="noopener noreferrer">
              {/* The server serves the picture itself, to this signed-in reviewer only. */}
              <img src={`${src}/${request.id}/${at}`} alt={`Picture at ${clock(at, tz)}`} loading="lazy" width={320} height={200} />
              <span>{clock(at, tz)}</span>
            </a>
          ))}
        </div>
      ) : <p className="hc-muted text-sm">No pictures to see.</p>}
      {request.pictures.length > 0 && alsoMay(w, desk.you).pictures && (
        <div className="flex flex-wrap items-center gap-2">
          <input className="hc-input dk-grow" aria-label="Note about these pictures" placeholder="Note (your team only)" maxLength={2000} value={note} onChange={(e) => setNote(e.target.value)} />
          <Button small variant="outline" disabled={act.busy} aria-pressed={request.status === "ok"} onClick={() => answer("ok")}>Matches</Button>
          <Button small variant="danger" disabled={act.busy} aria-pressed={request.status === "not_ok"} onClick={() => answer("not_ok")}>Does not match</Button>
        </div>
      )}
      <Problem problem={act.problem} clear={act.clear} />
    </li>
  );
}

export function PicturesTab({ src }: { src: string }) {
  const { w } = useDesk();
  if (!w.proof.requests.length) {
    return <EmptyState title="No picture checks">{w.proof.on ? "None were asked for in this submission's time." : "This participant has picture checks off."}</EmptyState>;
  }
  return (
    <div className="flex flex-col gap-3">
      <p className="hc-muted text-sm">Pictures are deleted 30 days after the first answer anyone gives.</p>
      <ul className="flex flex-col gap-5">{w.proof.requests.map((r) => <Request key={r.id} request={r} src={src} />)}</ul>
    </div>
  );
}

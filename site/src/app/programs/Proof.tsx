// Pictures the person sent for picture checks. Looking is written to their account activity, so thumbnails load only
// when they are about to be seen.
import { useRef, useState, type KeyboardEvent } from "react";
import { duration } from "../format";
import { Button } from "../ui/Button";
import { pictureSrc, problem, programPath, write } from "./api";
import { Problem } from "./parts";
import { clock, dateTime, range } from "./time";
import type { ProofRequest, Workspace } from "./types";

const STATUS: Record<ProofRequest["status"], string> = {
  open: "Asked, not sent yet", sent: "Waiting for your answer", ok: "Matches", not_ok: "Does not match", missed: "Not sent in time", not_reviewed: "Not looked at",
};

export function Proof({ w, csrf, timezone, reload }: { w: Workspace; csrf: string; timezone: string; reload: () => void }) {
  const [open, setOpen] = useState<{ request: ProofRequest; index: number } | null>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const waiting = w.status === "waiting" || w.status === "second_look" || w.appeal !== null;
  const show = (request: ProofRequest, index: number) => {
    setOpen({ request, index });
    dialog.current?.showModal();
  };
  const move = (by: number) => setOpen((o) => o && { ...o, index: (o.index + by + o.request.pictures.length) % o.request.pictures.length });
  const key = (event: KeyboardEvent) => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    move(event.key === "ArrowLeft" ? -1 : 1);
  };

  return (
    <section className="ui-widget" aria-labelledby="proof-title">
      <div className="ui-widget-head">
        <h2 id="proof-title" className="ui-widget-title">Pictures</h2>
        <p className="ui-widget-hint">Looking is recorded in their account activity. Times are in {timezone}</p>
      </div>
      {!w.proof.requests.length && <p className="text-dim">{w.proof.on ? "No pictures were asked for in these dates." : "Picture checks are off for this account."}</p>}
      {w.proof.requests.map((r) => (
        <div key={r.id} className="rf-proof">
          <div className="rf-proof-head">
            <p><strong>{r.why.charAt(0).toUpperCase() + r.why.slice(1)}</strong> <span className="ui-mono text-dim">{range(r.start_ms, r.end_ms, timezone)}</span></p>
            <span className="rf-chip" data-status={r.status}>{r.status === "sent" && !waiting ? "Not answered" : STATUS[r.status] ?? r.status}</span>
          </div>
          {r.pictures.length > 0 && (
            <ul className="rf-thumbs">
              {r.pictures.map((at, i) => (
                <li key={at}>
                  <button type="button" onClick={() => show(r, i)} aria-label={`Open picture ${i + 1} of ${r.pictures.length}, ${dateTime(at, timezone)}`}>
                    <img src={pictureSrc(w.program.slug, w.id, r.id, at)} alt="" loading="lazy" decoding="async" width={160} height={90} />
                    <span className="ui-mono">{clock(at, timezone)}</span>
                  </button>
                </li>
              ))}
            </ul>
          )}
          {r.note && <p className="ui-caption">Note: {r.note}</p>}
          {r.pictures.length > 0 && <p className="ui-caption">The pictures cover {duration(r.covered_secs)} of {duration((r.end_ms - r.start_ms) / 1000)}.</p>}
          {r.status === "sent" && waiting && <Answer w={w} request={r} when={range(r.start_ms, r.end_ms, timezone)} csrf={csrf} reload={reload} />}
        </div>
      ))}
      <dialog ref={dialog} className="rf-dialog rf-viewer" aria-label="Picture" onKeyDown={key} onClose={() => setOpen(null)}>
        {open && <>
          <img src={pictureSrc(w.program.slug, w.id, open.request.id, open.request.pictures[open.index])} alt={`Picture sent for: ${open.request.why}`} />
          <p className="ui-mono" aria-live="polite">{open.index + 1} of {open.request.pictures.length} · {clock(open.request.pictures[open.index], timezone)}</p>
          <p className="rf-actions justify-center">
            <Button size="lg" onClick={() => move(-1)} aria-label="Previous picture">←</Button>
            <Button size="lg" onClick={() => move(1)} aria-label="Next picture">→</Button>
            <Button size="lg" variant="ghost" onClick={() => dialog.current?.close()}>Close</Button>
          </p>
        </>}
      </dialog>
    </section>
  );
}

function Answer({ w, request, when, csrf, reload }: { w: Workspace; request: ProofRequest; when: string; csrf: string; reload: () => void }) {
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function answer(decision: "ok" | "not_ok") {
    setBusy(true);
    setError("");
    try {
      await write(`${programPath(w.program.slug)}/submissions/${w.id}/proof/${request.id}`, csrf, { decision, note: note.trim() });
      reload();
    } catch (failed) {
      setError(problem(failed));
      setBusy(false);
    }
  }
  return (
    <div className="rf-answer">
      <label className="rf-field">Note (optional)<input className="rf-input" name="picture-note" value={note} maxLength={500} onChange={(e) => setNote(e.target.value)} /></label>
      <Button disabled={busy} aria-label={`Matches, pictures of ${when}`} onClick={() => void answer("ok")}>Matches</Button>
      <Button disabled={busy} aria-label={`Doesn't match, pictures of ${when}`} onClick={() => void answer("not_ok")}>Doesn't match</Button>
      <Problem>{error}</Problem>
    </div>
  );
}

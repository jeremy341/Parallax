// Everything needed to decide, in one column. Nothing is sent without the confirmation shown here.
import { useEffect, useRef, useState, type ReactNode } from "react";
import { duration } from "../format";
import { Button } from "../ui/Button";
import { approvableSecs, CUT_REASONS, emptyDraft, missing, OUTCOMES, outcomeWord, reasonCodes, reasonText, type Draft } from "./logic";
import { HoursInput } from "./HoursInput";
import { insertReply } from "./logic";
import { useKept } from "./kept";
import { Problem, StatusChip } from "./parts";
import { Replies } from "./Replies";
import { clock, dateTime, localZone, range } from "./time";
import type { Decision, Outcome, Workspace } from "./types";

export interface PanelActions {
  set: (patch: Partial<Draft>) => void;
  setConfirming: (value: boolean) => void;
  start: (takeOver: boolean) => void;
  release: () => void;
  send: () => void;
  second: (agree: boolean, note: string) => void;
  next: () => void;
  discard: () => void;
}

export function DecisionPanel({ w, keep, draft, confirming, busy, error, act }: { w: Workspace; keep: string; draft: Draft; confirming: boolean; busy: boolean; error: string; act: PanelActions }) {
  const timezone = w.person.timezone ?? localZone;
  const mine = w.claim?.mine === true;
  const other = w.claim && !w.claim.mine ? w.claim : null;
  const held = w.status === "second_look" ? w.held : null;
  const open = w.status === "waiting" || w.status === "second_look" || w.appeal !== null;
  // The server's `can` says what would be accepted. The form also waits for the claim, so two people never fill it in.
  const decide = mine && w.can.decide && !held;
  const [taking, setTaking] = useState(false);

  return (
    <section className="ui-widget" aria-labelledby="decide-title">
      <h2 id="decide-title" className="ui-widget-title">{held ? "Second look" : w.appeal ? "Appeal" : open ? "Decision" : "Decided"}</h2>

      {w.sent_back && (
        <div className="rf-note">
          <p><strong>{w.sent_back.by}</strong> sent this back <span className="ui-caption">{dateTime(w.sent_back.at_ms, localZone)}, your time</span></p>
          {w.sent_back.note && <p className="rf-pre">{w.sent_back.note}</p>}
        </div>
      )}
      {w.round > 1 && w.earlier && (
        <div className="rf-note">
          <p className="rf-label">Last time</p>
          <Answer w={w} d={w.earlier} lead={w.earlier.by ? <><strong>{w.earlier.by}</strong> answered:</> : "The answer:"} />
        </div>
      )}
      {w.appeal && <div className="rf-note"><p className="rf-label">They ask</p><p className="rf-pre">{w.appeal.text}</p></div>}
      {w.appeal && w.decision && <Answer w={w} d={w.decision} lead={w.decision.by ? <>The answer they appeal, by <strong>{w.decision.by}</strong>:</> : "The answer they appeal:"} />}

      {other && (
        <div className="rf-note">
          <p><strong>{other.by}</strong> is reviewing this until {clock(other.until_ms, localZone)} (your time). You can read it, but not decide.</p>
          {w.can.claim && (taking ? (
            <p className="rf-actions mt-2">
              <span className="ui-caption">Their draft is not saved here.</span>
              <Button disabled={busy} onClick={() => act.start(true)}>Yes, take over</Button>
              <Button variant="ghost" onClick={() => setTaking(false)}>Leave it</Button>
            </p>
          ) : <p className="mt-2"><Button onClick={() => setTaking(true)}>Take over</Button></p>)}
        </div>
      )}
      {open && !mine && !other && w.can.claim && (
        <div className="rf-stack rf-start">
          <Button variant="primary" size="lg" disabled={busy} onClick={() => act.start(false)}>Start reviewing</Button>
          <p className="ui-caption">To decide, start reviewing. It is held for you for 30 minutes, renewed while you use the page.</p>
        </div>
      )}

      {held && <Answer w={w} d={held} lead={<><strong>{held.by}</strong> proposes:</>} note={held.note} />}
      {held && mine && w.can.second && <Second busy={busy} canAgree={w.connected || held.outcome !== "approved"} keep={`${keep}.second`} name={held.by} send={act.second} />}
      {held && !w.can.claim && <>
        <p className="ui-caption">Another reviewer confirms this. It cannot be the one who decided or the person who sent it.</p>
        <Button size="lg" disabled={busy} onClick={act.next}>Next submission</Button>
      </>}

      {decide && <Form w={w} draft={draft} confirming={confirming} busy={busy} act={act} />}
      {!held && open && !w.can.claim && <p className="text-dim">{w.appeal ? "Someone who took no part in the decision has to answer this." : "You cannot decide on this one."}</p>}

      {!open && (
        <div className="rf-stack">
          <p><StatusChip status={w.status} /></p>
          {w.decision && <Answer w={w} d={w.decision} lead={w.decision.by ? <><strong>{w.decision.by}</strong> decided:</> : "Decided:"} />}
          <Button size="lg" variant="primary" disabled={busy} onClick={act.next}>Next submission</Button>
        </div>
      )}

      <Problem>{error}</Problem>
      {(mine || JSON.stringify(draft) !== JSON.stringify(emptyDraft())) && (
        <p className="rf-actions">
          {mine && <Button variant="ghost" disabled={busy} onClick={act.release}>Stop reviewing</Button>}
          {JSON.stringify(draft) !== JSON.stringify(emptyDraft()) && <Button variant="ghost" disabled={busy} onClick={act.discard}>Discard draft</Button>}
        </p>
      )}
    </section>
  );
}

/** A decision as a reviewer reads it: the one held for them, or the one appealed. */
function Answer({ w, d, lead, note }: { w: Workspace; d: Decision; lead: ReactNode; note?: string }) {
  return (
    <div className="rf-stack">
      <p>{lead} <strong>{outcomeWord(d.outcome)}</strong>{d.approved_secs !== null && `, ${duration(d.approved_secs)} of ${duration(w.claimed_secs)}`}</p>
      {d.reasons.length > 0 && <ul className="rf-bullets">{d.reasons.map((r) => <li key={r.code}>{r.text}</li>)}</ul>}
      {d.message && <div><p className="rf-label">Message to the participant</p><blockquote className="rf-quote">{d.message}</blockquote></div>}
      {d.cuts.length > 0 && <div><p className="rf-label">Left out <span className="ui-caption">(times in {w.person.timezone ?? localZone})</span></p><ul className="rf-bullets">{d.cuts.map((c) => <li key={c.start_ms}><span className="ui-mono">{range(c.start_ms, c.end_ms, w.person.timezone ?? localZone)}</span> · {c.text ?? reasonText(c.reason)}</li>)}</ul></div>}
      {d.checks.length > 0 && <p className="ui-caption">Relied on: {d.checks.map((c) => c.title).join("; ")}</p>}
      {note && <div className="rf-note"><p className="rf-label">Private note</p><p className="rf-pre">{note}</p></div>}
    </div>
  );
}

function Second({ busy, canAgree, keep, name, send }: { busy: boolean; canAgree: boolean; keep: string; name: string; send: (agree: boolean, note: string) => void }) {
  const [note, setNote] = useKept(keep, "");
  const [choice, setChoice] = useState<boolean | null>(null);
  const confirm = useRef<HTMLDivElement>(null);
  useEffect(() => { if (choice !== null) confirm.current?.focus(); }, [choice]);
  const needsNote = choice === false && !note.trim();
  return (
    <div className="rf-stack">
      <label className="rf-field">Note for {name}<textarea className="rf-input" name="second-note" rows={3} maxLength={2000} value={note} onChange={(e) => setNote(e.target.value)} /></label>
      {choice === null ? (
        <p className="rf-actions">
          <Button variant="primary" size="lg" disabled={!canAgree} onClick={() => setChoice(true)}>Agree</Button>
          <Button size="lg" onClick={() => setChoice(false)}>Send back</Button>
        </p>
      ) : (
        <div className="rf-confirm" ref={confirm} tabIndex={-1}>
          <p><strong>{choice ? "Agree? The participant will see this decision." : "Send it back to the queue?"}</strong></p>
          {needsNote && <p className="rf-problem">Write a note that says why.</p>}
          <p className="rf-actions">
            <Button variant="primary" size="lg" disabled={busy || needsNote} onClick={() => send(choice, note.trim())}>{choice ? "Yes, agree" : "Yes, send back"}</Button>
            <Button variant="ghost" size="lg" onClick={() => setChoice(null)}>Not yet</Button>
          </p>
        </div>
      )}
    </div>
  );
}

/** When the answer goes out. The server decides whether a second reviewer comes first. */
function afterSend(w: Workspace, outcome: Outcome | null) {
  if (w.appeal || !w.second_look || outcome === "changes") return "The program is told now. This is what the participant sees.";
  if (outcome === "rejected") return "A second reviewer confirms it before anybody else sees it.";
  return "The program is told now, unless a second reviewer has to confirm it first.";
}

function Form({ w, draft, confirming, busy, act }: { w: Workspace; draft: Draft; confirming: boolean; busy: boolean; act: PanelActions }) {
  const timezone = w.person.timezone ?? localZone;
  const most = approvableSecs(w.claimed_secs, w.counted_secs, w.stretches, draft.cuts, w.stretches_more);
  const hours = draft.approved_secs ?? most;
  const lack = missing(draft, w.claimed_secs, most, w.connected);
  const fewer = draft.outcome === "approved" && hours < w.claimed_secs;
  // Stretches left out carry their own reasons, so none are asked again.
  const codes = draft.outcome && !(draft.outcome === "approved" && draft.cuts.length) ? reasonCodes(draft.outcome, fewer) : [];
  const confirm = useRef<HTMLDivElement>(null);
  // Focus the question, not its button, so that a second key press cannot send by accident.
  useEffect(() => { if (confirming) confirm.current?.focus(); }, [confirming]);
  const flip = (list: string[], value: string, on: boolean) => (on ? [...list, value] : list.filter((v) => v !== value));
  const summary = draft.outcome === "approved" ? `Approve ${duration(hours)} of ${duration(w.claimed_secs)}` : draft.outcome && outcomeWord(draft.outcome);

  return (
    <div className="rf-stack">
      <fieldset>
        <legend className="rf-label">Outcome</legend>
        <div className="rf-outcomes">
          {OUTCOMES.map(([id, label]: readonly [Outcome, string], i) => (
            <label key={id} className="rf-choice">
              <input type="radio" name="outcome" disabled={id === "approved" && !w.connected} checked={draft.outcome === id} onChange={() => act.set({ outcome: id })} />
              <span><strong>{label}</strong></span>
              <kbd aria-hidden="true">{i + 1}</kbd>
            </label>
          ))}
        </div>
      </fieldset>

      {draft.outcome === "approved" && (
        <div>
          <HoursInput label="Approved time" secs={hours} onChange={(secs) => act.set({ approved_secs: secs })} />
          <p className="ui-caption mt-1">
            At most {duration(most)}{draft.cuts.length > 0 && " after the cuts"}.
            {draft.approved_secs !== null && draft.approved_secs !== most && <> <button type="button" className="ui-link" onClick={() => act.set({ approved_secs: null })}>Use {duration(most)}</button></>}
            {w.stretches_more > 0 && " Some stretches are not listed, so the server may allow a little less."}
          </p>
        </div>
      )}

      {draft.cuts.length > 0 && (
        <div>
          <p className="rf-label">Left out{draft.outcome && draft.outcome !== "approved" && " (only used when you approve)"} <span className="ui-caption">(times in {timezone})</span></p>
          <ul className="rf-cuts">
            {draft.cuts.map((cut) => (
              <li key={`${cut.start_ms}-${cut.end_ms}`}>
                <span className="ui-mono">{range(cut.start_ms, cut.end_ms, timezone)}</span>
                <Button size="sm" variant="ghost" onClick={() => act.set({ cuts: draft.cuts.filter((c) => c !== cut) })}>Remove</Button>
                <select className="rf-input" name="cut-reason" aria-label={`Reason for leaving out ${range(cut.start_ms, cut.end_ms, timezone)}`} value={cut.reason}
                  onChange={(e) => act.set({ cuts: draft.cuts.map((c) => (c === cut ? { ...c, reason: e.target.value } : c)) })}>
                  {CUT_REASONS.map((code) => <option key={code} value={code}>{reasonText(code)}</option>)}
                </select>
              </li>
            ))}
          </ul>
        </div>
      )}

      {codes.length > 0 && (
        <fieldset>
          <legend className="rf-label">Reasons</legend>
          {codes.map((code) => (
            <label key={code} className="rf-check">
              <input type="checkbox" name="reasons" checked={draft.reasons.includes(code)} onChange={(e) => act.set({ reasons: flip(draft.reasons, code, e.target.checked) })} />
              {reasonText(code)}
            </label>
          ))}
        </fieldset>
      )}

      {w.checks.length > 0 && draft.outcome && (
        <fieldset>
          <legend className="rf-label">Checks you relied on (the participant sees these)</legend>
          {w.checks.map((check) => (
            <label key={check.id} className="rf-check">
              <input type="checkbox" name="checks" checked={draft.checks.includes(check.id)} onChange={(e) => act.set({ checks: flip(draft.checks, check.id, e.target.checked) })} />
              {check.title}
            </label>
          ))}
        </fieldset>
      )}

      <div className="rf-message">
        <label className="rf-field">Message to the participant
          <textarea className="rf-input" name="message" rows={4} maxLength={4000} value={draft.message} onChange={(e) => act.set({ message: e.target.value })} />
        </label>
        {w.replies.length > 0 && <Replies replies={w.replies} insert={(reply) => act.set({ message: insertReply(draft.message, reply) })} />}
      </div>
      <label className="rf-field">Private note
        <textarea className="rf-input" name="private-note" rows={2} maxLength={2000} value={draft.note} onChange={(e) => act.set({ note: e.target.value })} />
      </label>

      <div className="rf-send">
        {lack.length > 0 && <div className="rf-missing" aria-live="polite"><p>Still needed:</p><ul>{lack.map((m) => <li key={m}>{m}</li>)}</ul></div>}
        {confirming && lack.length === 0 ? (
          <div className="rf-confirm" ref={confirm} tabIndex={-1} role="group" aria-label="Confirm the decision">
            <p><strong>{summary}?</strong> {afterSend(w, draft.outcome)}</p>
            <p className="rf-actions">
              <Button variant="primary" size="lg" disabled={busy} onClick={act.send}>{busy ? "Sending…" : "Yes, send it"}</Button>
              <Button variant="ghost" size="lg" onClick={() => act.setConfirming(false)}>Not yet</Button>
            </p>
          </div>
        ) : (
          <Button variant="primary" size="lg" disabled={lack.length > 0 || busy} onClick={() => act.setConfirming(true)}>Send decision</Button>
        )}
      </div>
    </div>
  );
}

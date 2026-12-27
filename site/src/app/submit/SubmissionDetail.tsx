import { useState } from "react";
import { duration, shortDate } from "../format";
import { Button, buttonClass } from "../ui/Button";
import { Facts, PageHead } from "../ui/calm";
import { problem, useGet, write } from "./api";
import { CheckList } from "./CheckList";
import { outcomeWord } from "./logic";
import { AppLink, appHref, Loaded, Outside, Problem, StatusChip } from "./parts";
import { SubmissionForm } from "./SubmissionForm";
import { date, dateTime, range } from "./time";
import type { Mine } from "./types";

const root = "/app/submissions/";

export function SubmissionDetail({ id, editing, csrf, account, timezone, location }: { id: number; editing: boolean; csrf: string; account: string; timezone: string; location: string }) {
  const [load, reload] = useGet<Mine>(`/api/app/submissions/${id}`);
  return <Loaded load={load} retry={reload} back={appHref(root, location)}>{(s) =>
    editing && s.can.edit
      ? <SubmissionForm csrf={csrf} account={account} timezone={timezone} location={location} editing={s} onSent={reload} />
      : <Detail s={s} csrf={csrf} timezone={timezone} location={location} reload={reload} />
  }</Loaded>;
}

const HEADLINE: Record<string, string> = {
  waiting: "It is with the reviewers. The oldest go first, and some decisions are checked by a second person before you see them.",
  second_look: "It is with the reviewers. Some decisions are checked by a second person before you see them.",
  approved: "Everything you claimed was approved.",
  rejected: "Not accepted.",
  changes: "The reviewer asked for changes. Make them, then send it again.",
  withdrawn: "You withdrew this. Its time can be used in another submission.",
};

function Detail({ s, csrf, timezone, location, reload }: { s: Mine; csrf: string; timezone: string; location: string; reload: () => void }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [asking, setAsking] = useState<"withdraw" | "appeal" | null>(null);
  const [text, setText] = useState("");
  const d = s.decision;
  const appealOpen = s.appeal !== null && s.appeal.answered_ms === null;

  async function act(action: "withdraw" | "appeal") {
    if (action === "appeal" && !text.trim()) return setError("Say what you want looked at again.");
    setBusy(true);
    setError("");
    try {
      await write(`/api/app/submissions/${s.id}/${action}`, csrf, action === "appeal" ? { text: text.trim() } : {});
      setAsking(null);
      reload();
    } catch (failed) {
      setError(problem(failed));
    } finally {
      setBusy(false);
    }
  }

  const big = s.status === "approved" && s.approved_secs !== null ? { value: s.approved_secs, label: "Approved time" } : { value: s.claimed_secs, label: "Claimed time" };

  return <>
    <p><AppLink href={appHref(root, location)}>← Submissions</AppLink></p>
    <PageHead title={s.title} line={`${s.program.name} · sent ${date(s.submitted_ms, timezone)}${s.round > 1 ? ` · round ${s.round}` : ""}`}
      actions={<StatusChip status={s.status} label={appealOpen ? "Appeal waiting" : undefined} />} />

    <section className="hero-card" aria-label="Result">
      <div className="hero-main">
        <p className="hero-label">{big.label}</p>
        <p className="hero-total">{duration(big.value)}</p>
        <p>{appealOpen ? "Your appeal is waiting. Someone who took no part in the decision will answer it."
          : s.status === "approved" && s.approved_secs !== null && s.approved_secs < s.claimed_secs ? "Approved with less than you claimed. The reasons are below."
          : HEADLINE[s.status] ?? HEADLINE.second_look}</p>
      </div>
      <Facts items={[
        ...(big.label === "Approved time" ? [{ label: "Claimed", value: duration(s.claimed_secs) }] : []),
        { label: "Counted in these dates", value: duration(s.counted_secs) },
      ]} />
    </section>

    {d && (
      <section className="ui-widget" aria-labelledby="decision-title">
        <div className="ui-widget-head">
          <h2 id="decision-title" className="ui-widget-title">{s.status === "waiting" ? "Earlier answer" : "Reviewer's answer"}: {outcomeWord(d.outcome)}</h2>
          <p className="ui-widget-hint">{date(d.at_ms, timezone)}</p>
        </div>
        {d.message && <blockquote className="rf-quote">{d.message}</blockquote>}
        {d.reasons.length > 0 && <div><h3 className="rf-label">Reasons</h3><ul className="rf-bullets">{d.reasons.map((r) => <li key={r.code}>{r.text}</li>)}</ul></div>}
        {d.cuts.length > 0 && <div>
          <h3 className="rf-label">Stretches left out</h3>
          <ul className="rf-bullets">{d.cuts.map((c) => <li key={c.start_ms}><span className="ui-mono">{range(c.start_ms, c.end_ms, timezone)}</span> · {c.text ?? c.reason}</li>)}</ul>
        </div>}
        {d.checks.length > 0 && <div><h3 className="rf-label">Checks the reviewer relied on</h3><CheckList checks={d.checks} timezone={timezone} /></div>}
      </section>
    )}

    {s.appeal && (
      <section className="ui-widget">
        <div className="ui-widget-head">
          <h2 className="ui-widget-title">Your appeal</h2>
          <p className="ui-widget-hint">{s.appeal.answered_ms === null ? "Waiting for an answer" : `Answered ${date(s.appeal.answered_ms, timezone)}`}</p>
        </div>
        <p className="rf-pre">{s.appeal.text}</p>
      </section>
    )}

    {(s.can.edit || s.can.withdraw || s.can.appeal) && (
      <section className="ui-widget">
        <p className="rf-actions">
          {s.can.edit && <AppLink className={buttonClass("primary", "lg")} href={appHref(root, location, { id: s.id, edit: 1 })}>Edit and send again</AppLink>}
          {s.can.appeal && asking !== "appeal" && <Button size="lg" onClick={() => { setAsking("appeal"); setError(""); }}>Appeal</Button>}
          {s.can.withdraw && asking !== "withdraw" && <Button size="lg" variant="ghost" onClick={() => { setAsking("withdraw"); setError(""); }}>Withdraw</Button>}
        </p>
        {s.can.appeal && s.appeal_until_ms !== null && <p className="ui-caption">You can appeal once, until {date(s.appeal_until_ms, timezone)}.</p>}
        {asking === "appeal" && (
          <div className="rf-stack">
            <label className="rf-field">What should be looked at again?<textarea className="rf-input" rows={4} maxLength={2000} value={text} onChange={(e) => setText(e.target.value)} autoFocus /></label>
            <p className="rf-actions">
              <Button variant="primary" disabled={busy} onClick={() => void act("appeal")}>Send appeal</Button>
              <Button variant="ghost" onClick={() => setAsking(null)}>Cancel</Button>
            </p>
          </div>
        )}
        {asking === "withdraw" && (
          <div className="rf-confirm">
            <p><strong>Withdraw this submission?</strong> No one will review it, and its time becomes free to use again.</p>
            <p className="rf-actions">
              <Button variant="primary" disabled={busy} onClick={() => void act("withdraw")}>Yes, withdraw</Button>
              <Button variant="ghost" onClick={() => setAsking(null)}>Keep it</Button>
            </p>
          </div>
        )}
        <Problem>{error}</Problem>
      </section>
    )}

    <section className="ui-widget" aria-labelledby="sent-title">
      <h2 id="sent-title" className="ui-widget-title">What you sent</h2>
      <p className="rf-pre">{s.description}</p>
      <dl className="rf-terms">
        <div><dt>Repository</dt><dd><Outside url={s.repo_url} /></dd></div>
        <div><dt>Demo</dt><dd><Outside url={s.demo_url} /></dd></div>
        <div><dt>Projects</dt><dd>{s.projects.join(", ")}</dd></div>
        <div><dt>Dates</dt><dd>{shortDate(s.from)} – {shortDate(s.to)}</dd></div>
      </dl>
    </section>

    <section className="ui-widget" aria-labelledby="timeline-title">
      <h2 id="timeline-title" className="ui-widget-title">Timeline</h2>
      <ol className="rf-timeline">
        {s.timeline.map((t, i) => (
          <li key={i}><span className="ui-mono">{dateTime(t.at_ms, timezone)}</span><span>{t.text}<span className="ui-caption"> · {t.by === "you" ? "you" : t.by === "server" ? "automatic" : "reviewer"}</span></span></li>
        ))}
      </ol>
    </section>
    <p className="ui-caption"><a className="ui-link" href="/docs/submissions/">How review works</a></p>
  </>;
}

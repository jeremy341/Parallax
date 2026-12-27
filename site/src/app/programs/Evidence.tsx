// The record behind a submission, in the order a reviewer reads it.
import { useState, type FormEvent } from "react";
import { countedClassDisplay, duration } from "../format";
import { emptySplit, groupOf, splitOf, splitParts } from "../split";
import { Button } from "../ui/Button";
import { Facts, SplitWithKey } from "../ui/calm";
import { DataTable } from "../ui/DataTable";
import { DayColumns, type Column } from "../ui/DayColumns";
import { programPath, write } from "./api";
import { daysBetween, outcomeWord } from "./logic";
import { AppLink, Info, Outside, Problem, StatusChip } from "./parts";
import { byDays, clock, date, dateTime, day as shortDay, localZone } from "./time";
import type { Workspace } from "./types";
import { useAction } from "./useAction";

const zoneOf = (w: Workspace) => w.person.timezone ?? localZone;
const submissionPath = (w: Workspace) => `${programPath(w.program.slug)}/submissions/${w.id}`;

export function Overview({ w }: { w: Workspace }) {
  const parts = splitParts(splitOf(w.kinds.map((k) => ({ kind: k.kind, seconds: k.secs }))));
  const changed = w.connected && Math.abs(w.counted_now_secs - w.counted_secs) >= 60;
  return (
    <section className="hero-card" aria-label="Claimed and counted time">
      <div className="hero-main">
        <p className="hero-label">Claimed, of {duration(w.counted_secs)} counted</p>
        <p className="hero-total">{duration(w.claimed_secs)}</p>
        {w.kinds.length > 0 && <SplitWithKey parts={parts} label="Counted time by kind" />}
        {changed && <p className="rf-problem mt-2">Counted time for these dates is now {duration(w.counted_now_secs)}. It was {duration(w.counted_secs)} when sent.</p>}
      </div>
      <Facts items={[
        { label: "Agent runtime", value: duration(w.agent_secs), note: "not added", striped: true },
        { label: "Input seen", value: duration(w.input_secs), note: <Info about="input seen">Seconds with keyboard or mouse input. Reading and prompting time without input counts too.</Info> },
        ...(w.person.computers === null ? [] : [{ label: "Computers", value: w.person.computers }]),
        { label: "Dates", value: `${shortDay(w.from)} – ${shortDay(w.to)}` },
      ]} />
    </section>
  );
}

export function Days({ w, cut, onCut }: { w: Workspace; cut: (start: number, end: number) => boolean; onCut?: (start: number, end: number) => void }) {
  const timezone = zoneOf(w);
  const byDay = new Map(w.days.map((d) => [d.day, d]));
  const columns: Column[] = daysBetween(w.from, w.to).map((day) => {
    const found = byDay.get(day);
    const split = emptySplit();
    for (const k of found?.kinds ?? []) split[groupOf(k.kind)] += k.secs;
    return { key: day, label: shortDay(day), counted_s: found?.secs ?? 0, agent_s: 0, split };
  });
  const busiest = w.days.reduce((best, d) => (d.secs > (best?.secs ?? 0) ? d : best), w.days[0]);
  const [chosen, setChosen] = useState<string>();
  const day = chosen ?? busiest?.day;
  const rows = byDays(w.stretches, timezone).filter((s) => s.day === day);
  // With one project the column would only repeat its name.
  const several = w.projects.length > 1;
  return (
    <section className="ui-widget" aria-labelledby="days-title">
      <div className="ui-widget-head">
        <h2 id="days-title" className="ui-widget-title">Days</h2>
        <p className="ui-widget-hint">Times are in {timezone}</p>
      </div>
      <DayColumns columns={columns} label="Counted time by day" agent={false} selected={day} onSelect={setChosen} />
      {day && <>
        <h3 className="rf-label">Stretches on {shortDay(day)}</h3>
        {rows.length ? (
          <div className="rf-rows"><DataTable caption={`Counted stretches on ${shortDay(day)}`} dense>
            <thead><tr><th scope="col">Time</th><th scope="col" className="num">Length</th><th scope="col">Kind</th>{several && <th scope="col">Project</th>}{onCut && <th scope="col"><span className="sr-only">Leave out</span></th>}</tr></thead>
            <tbody>{rows.map((s) => {
              const out = cut(s.start_ms, s.end_ms);
              return (
                <tr key={s.start_ms} data-out={out || undefined}>
                  <td className="ui-mono whitespace-nowrap">{clock(s.start_ms, timezone)}–{clock(s.end_ms, timezone)}</td>
                  <td className="num">{duration((s.end_ms - s.start_ms) / 1000)}</td>
                  <td>{countedClassDisplay(s.kind).label}</td>
                  {several && <td>{s.project}</td>}
                  {onCut && <td className="num rf-end"><Button size="sm" variant="ghost" aria-label={`${out ? "Put back" : "Leave out"} ${clock(s.start_ms, timezone)}–${clock(s.end_ms, timezone)}`} onClick={() => onCut(s.start_ms, s.end_ms)}>{out ? "Put back" : "Leave out"}</Button></td>}
                </tr>
              );
            })}</tbody>
          </DataTable></div>
        ) : <p className="text-dim">Nothing counted on this day.</p>}
        {w.stretches_more > 0 && <p className="ui-caption">{w.stretches_more} more stretches are not listed.</p>}
      </>}
    </section>
  );
}

const GITHUB = { match: "Matches", differ: "Differs", missing: "Not on GitHub" } as const;

export function Commits({ w }: { w: Workspace }) {
  const timezone = zoneOf(w);
  const state = { waiting: w.status === "withdrawn" ? "Withdrawn before GitHub answered." : "GitHub has not answered yet.", done: "", off: "GitHub checks are off on this server.", failed: "GitHub could not be asked. Run the checks again later." }[w.github.state];
  return (
    <section className="ui-widget" aria-labelledby="commits-title">
      <div className="ui-widget-head">
        <h2 id="commits-title" className="ui-widget-title">Commits</h2>
        <p className="ui-widget-hint">Times are in {timezone}</p>
      </div>
      {state && <p className="ui-caption">{state}</p>}
      {w.github.repos.map((r) => (
        <div key={r.url} className="rf-repo">
          <p><Outside url={r.url} /></p>
          {r.error ? <p className="rf-problem">{r.error}</p> : (
            <p className="ui-caption">
              {[`${r.matched} ${r.matched === 1 ? "matches" : "match"}`, `${r.differ} ${r.differ === 1 ? "differs" : "differ"}`, `${r.missing} not on GitHub`, `${r.unseen} on GitHub not seen on their computers`,
                r.fork_of ? `fork of ${r.fork_of}` : "not a fork", r.created_ms !== null && `made ${date(r.created_ms, timezone)}`, r.readme === null ? false : r.readme ? "has a README" : "no README"].filter(Boolean).join(" · ")}
            </p>
          )}
        </div>
      ))}
      {w.commits.length ? (
        <div className="rf-rows"><DataTable caption="Commits in these dates" dense>
          <thead><tr><th scope="col">Commit</th><th scope="col">When</th><th scope="col">Project</th><th scope="col" className="num">Files</th><th scope="col" className="num">Lines</th><th scope="col">GitHub</th></tr></thead>
          <tbody>{w.commits.map((c) => (
            <tr key={c.sha}>
              <th scope="row" className="ui-mono">{c.url ? <Outside url={c.url}>{c.sha.slice(0, 7)}</Outside> : c.sha.slice(0, 7)}</th>
              <td className="whitespace-nowrap">{dateTime(c.at_ms, timezone)}</td>
              <td>{c.project}</td>
              <td className="num">{c.files}<span className="rf-narrow"> {c.files === 1 ? "file" : "files"}</span></td>
              <td className="num ui-mono">+{c.added} −{c.removed}</td>
              <td data-warn={c.github === "missing" || c.github === "differ" || undefined}><span className="rf-narrow">GitHub: </span>{c.github ? GITHUB[c.github] : "Not checked"}</td>
            </tr>
          ))}</tbody>
        </DataTable></div>
      ) : <p className="text-dim">No commits seen in these dates.</p>}
      {w.commits_more > 0 && <p className="ui-caption">{w.commits_more} more commits are not listed.</p>}
    </section>
  );
}

export function Others({ w, program, location }: { w: Workspace; program: string; location: string }) {
  if (!w.others.length) return null;
  return (
    <section className="ui-widget" aria-labelledby="others-title">
      <h2 id="others-title" className="ui-widget-title">Their other submissions here</h2>
      <ul className="rf-plain">
        {w.others.map((o) => (
          <li key={o.id}>
            <span><AppLink location={location} to={{ program, view: "submission", id: o.id }}>{o.title}</AppLink>
              <span className="ui-caption block">@{o.username} · {date(o.submitted_ms, zoneOf(w))}{o.approved_secs !== null && ` · ${duration(o.approved_secs)} approved`}{o.same_repo && " · same repository"}</span>
            </span>
            <StatusChip status={o.status} />
          </li>
        ))}
      </ul>
    </section>
  );
}

export function Notes({ w, csrf, reload }: { w: Workspace; csrf: string; reload: () => void }) {
  const [body, setBody] = useState("");
  const { busy, error, run } = useAction();
  const add = (event: FormEvent) => {
    event.preventDefault();
    if (!body.trim()) return;
    void run(async () => {
      await write(`${submissionPath(w)}/notes`, csrf, { body: body.trim() });
      setBody("");
      reload();
    });
  };
  return (
    <section className="ui-widget" aria-labelledby="notes-title">
      <div className="ui-widget-head">
        <h2 id="notes-title" className="ui-widget-title">Reviewer notes</h2>
        <p className="ui-widget-hint">Only this program's reviewers see these. Times are yours ({localZone})</p>
      </div>
      {w.notes.length > 0 && <ul className="rf-plain">{w.notes.map((n, i) => <li key={i}><span><span className="rf-pre block">{n.text}</span><span className="ui-caption block">{n.by} · {dateTime(n.at_ms, localZone)}</span></span></li>)}</ul>}
      <form className="rf-stack" onSubmit={add}>
        <label className="rf-field">Add a note<textarea className="rf-input" name="note" rows={2} maxLength={2000} value={body} onChange={(e) => setBody(e.target.value)} /></label>
        <p><Button type="submit" disabled={busy || !body.trim()}>Add note</Button></p>
        <Problem>{error}</Problem>
      </form>
    </section>
  );
}

export function History({ w, csrf, reload }: { w: Workspace; csrf: string; reload: () => void }) {
  const [reason, setReason] = useState("");
  const [reopening, setReopening] = useState(false);
  const { busy, error, run } = useAction();
  const act = (path: "recheck" | "reopen", body: object = {}) => void run(async () => {
    await write(`${submissionPath(w)}/${path}`, csrf, body);
    setReopening(false);
    reload();
  });
  const open = w.status === "waiting" || w.status === "second_look" || w.appeal !== null;
  return (
    <section className="ui-widget" aria-labelledby="history-title">
      <div className="ui-widget-head">
        <h2 id="history-title" className="ui-widget-title">History</h2>
        <p className="ui-widget-hint">Times are yours ({localZone})</p>
      </div>
      <ol className="rf-timeline">
        {w.history.map((h, i) => (
          <li key={i}><span className="ui-mono">{dateTime(h.at_ms, localZone)}</span><span>{h.text}<span className="ui-caption"> · {h.by}</span>{h.detail && <span className="ui-caption block">{h.detail}</span>}</span></li>
        ))}
      </ol>
      {w.decision && <p className="ui-caption">Last decision: {outcomeWord(w.decision.outcome)}{w.decision.approved_secs !== null && `, ${duration(w.decision.approved_secs)}`}.</p>}
      <p className="rf-actions">
        {open && w.connected && <Button disabled={busy} onClick={() => act("recheck")}>Run the checks again</Button>}
        {w.can.reopen && !reopening && <Button variant="ghost" onClick={() => setReopening(true)}>Open this decision again</Button>}
        {w.checked_ms !== null && w.connected && <span className="ui-caption">Checked {dateTime(w.checked_ms, localZone)}</span>}
      </p>
      {reopening && (
        <div className="rf-confirm">
          <label className="rf-field">Why is it being opened again? (goes on the history)<input className="rf-input" name="reopen-reason" value={reason} maxLength={500} onChange={(e) => setReason(e.target.value)} autoFocus /></label>
          <p className="rf-actions">
            <Button variant="primary" disabled={busy || !reason.trim()} onClick={() => act("reopen", { reason: reason.trim() })}>Open again</Button>
            <Button variant="ghost" onClick={() => setReopening(false)}>Cancel</Button>
          </p>
        </div>
      )}
      <Problem>{error}</Problem>
    </section>
  );
}

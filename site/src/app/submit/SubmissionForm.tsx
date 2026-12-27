import { useState, type FormEvent } from "react";
import { duration, shortDate } from "../format";
import { Button, buttonClass } from "../ui/Button";
import { PageHead, SplitBar, type Part } from "../ui/calm";
import { DayColumns } from "../ui/DayColumns";
import { problem, useGet, write } from "./api";
import { forget, useKept } from "./kept";
import { daysBetween, webLink } from "./logic";
import { AppLink, appHref, Empty, go, Loaded, Problem } from "./parts";
import { date, dayOf } from "./time";
import type { Mine, Preview, SubmissionsHome } from "./types";
import { HoursInput } from "./HoursInput";

const root = "/app/submissions/";

/** What a reviewer of the chosen program gets to see, said before anything is sent. */
export const REVIEWERS_SEE = [
  "Your name, username, timezone, how many computers you use, and your trust level.",
  "For the chosen projects and dates: counted time by day and kind, when each stretch was, agent runtime and input seen.",
  "Commit ids, times, sizes and file counts, and what GitHub says about them.",
  "What the automatic checks found, with the times.",
  "Pictures you sent for picture checks in these dates, if any.",
  "Your other submissions.",
];

export function SubmissionForm({ csrf, account, timezone, location, editing, onSent }: { csrf: string; account: string; timezone: string; location: string; editing?: Mine; onSent?: () => void }) {
  const [load, reload] = useGet<SubmissionsHome>("/api/app/submissions");
  const back = appHref(root, location, editing ? { id: editing.id } : {});
  return <Loaded load={load} retry={reload} back={back}>{(home) =>
    !editing && !(home.enabled && home.programs.length)
      ? <Empty title="No program is open" text="There is nothing to send a project to right now."><AppLink className={buttonClass()} href={back}>Back</AppLink></Empty>
      : <Form home={home} csrf={csrf} account={account} timezone={timezone} location={location} editing={editing} back={back} onSent={onSent} />
  }</Loaded>;
}

function Form({ home, csrf, account, timezone, location, editing, back, onSent }: { home: SubmissionsHome; csrf: string; account: string; timezone: string; location: string; editing?: Mine; back: string; onSent?: () => void }) {
  const today = dayOf(Date.now(), timezone);
  // Kept in this tab until it is sent or cancelled. The box about what reviewers see is ticked anew each time.
  const kept = `submit.${account}.${editing ? `${editing.id}.${editing.round}` : "new"}`;
  const [fields, setFields] = useKept(kept, {
    program: editing?.program.slug ?? (home.programs.length === 1 ? home.programs[0].slug : ""),
    projects: editing?.projects ?? [],
    from: editing?.from ?? dayOf(Date.now() - 13 * 86_400_000, timezone),
    to: editing?.to ?? today,
    claim: editing ? editing.claimed_secs : (null as number | null),
    title: editing?.title ?? "",
    description: editing?.description ?? "",
    repo: editing?.repo_url ?? "",
    demo: editing?.demo_url ?? "",
  });
  const { program, projects, from, to, claim, title, description, repo, demo } = fields;
  const set = (patch: Partial<typeof fields>) => setFields((f) => ({ ...f, ...patch }));
  const [agree, setAgree] = useState(false);
  const [tried, setTried] = useState(false);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState("");

  const datesOk = from !== "" && to !== "" && from <= to;
  const query = new URLSearchParams(projects.map((p) => ["projects", p]));
  query.set("from", from);
  query.set("to", to);
  if (editing) query.set("id", String(editing.id));
  const [preview, retryPreview] = useGet<Preview>(projects.length && datesOk ? `/api/app/submissions/preview?${query}` : null);
  const available = preview.state === "ready" ? preview.data.available_secs : null;
  const claimed = claim ?? available ?? 0;

  const missing = [
    !program && "Choose a program.",
    !projects.length && "Choose at least one project.",
    !datesOk && "Choose a first and a last day, in that order.",
    datesOk && daysBetween(from, to).length > 92 && "Choose 92 days or fewer.",
    projects.length > 20 && "Choose 20 projects or fewer.",
    projects.length && datesOk && available === null && "Wait for the time to be worked out.",
    available !== null && claimed < 60 && (available < 60 ? "There is no time to claim in these dates." : "Claim at least one minute."),
    available !== null && claimed > available && `Claim at most ${duration(available)}.`,
    !title.trim() && "Give it a title.",
    !description.trim() && "Say what you made.",
    !webLink(repo) && "Add the repository address, starting with https://.",
    !webLink(demo) && "Add the demo address, starting with https://.",
    !agree && "Tick the box to say you have read what reviewers see.",
  ].filter(Boolean) as string[];

  function toggle(id: string, on: boolean) {
    const url = home.projects.find((p) => p.id === id)?.repo_url;
    set({ projects: on ? [...projects, id] : projects.filter((p) => p !== id), claim: null, ...(on && url && !repo ? { repo: url } : {}) });
  }

  async function send(event: FormEvent) {
    event.preventDefault();
    setTried(true);
    if (missing.length || sending) return;
    setSending(true);
    setError("");
    const body = { title: title.trim(), description: description.trim(), repo_url: repo.trim(), demo_url: demo.trim(), projects, from, to, claimed_secs: Math.round(claimed), agree: true };
    try {
      if (editing) {
        await write(`/api/app/submissions/${editing.id}/resubmit`, csrf, body);
        forget(kept);
        onSent?.();
        go(appHref(root, location, { id: editing.id }));
      } else {
        const { id } = await write<{ id: number }>("/api/app/submissions", csrf, { program, ...body });
        forget(kept);
        go(appHref(root, location, { id }));
      }
    } catch (failed) {
      setError(problem(failed));
      setSending(false);
    }
  }

  const listed = [...home.projects];
  for (const id of editing?.projects ?? []) if (!listed.some((p) => p.id === id)) listed.push({ id, last_ms: 0, repo_url: null });

  return (
    <form className="rf-form" onSubmit={send} noValidate>
      <p><AppLink href={back}>← {editing ? editing.title : "Submissions"}</AppLink></p>
      <PageHead title={editing ? "Edit and send again" : "New submission"} />

      <fieldset className="ui-widget">
        <legend className="sr-only">Program</legend>
        <h2 className="ui-widget-title" aria-hidden="true">Program</h2>
        {editing ? <p>{editing.program.name}</p> : (
          <div className="rf-choices">
            {home.programs.map((p) => (
              <label key={p.slug} className="rf-choice">
                <input type="radio" name="program" checked={program === p.slug} onChange={() => set({ program: p.slug })} />
                <span><strong>{p.name}</strong><span className="ui-caption">{p.about}</span></span>
              </label>
            ))}
          </div>
        )}
      </fieldset>

      <section className="ui-widget" aria-labelledby="time-title">
        <h2 id="time-title" className="ui-widget-title">Time</h2>
        <fieldset>
          <legend className="rf-label">Projects</legend>
          {listed.length ? <div className="rf-choices rf-choices-grid">
            {listed.map((p) => (
              <label key={p.id} className="rf-choice">
                <input type="checkbox" checked={projects.includes(p.id)} onChange={(e) => toggle(p.id, e.target.checked)} />
                <span><strong>{p.id}</strong>{p.last_ms > 0 && <span className="ui-caption">last active {date(p.last_ms, timezone)}</span>}</span>
              </label>
            ))}
          </div> : <p className="text-dim">No tracked projects yet.</p>}
        </fieldset>
        <div className="rf-row">
          <label className="rf-field">First day<input className="rf-input" type="date" value={from} max={today} onChange={(e) => set({ from: e.target.value, claim: null })} required /></label>
          <label className="rf-field">Last day<input className="rf-input" type="date" value={to} max={today} onChange={(e) => set({ to: e.target.value, claim: null })} required /></label>
        </div>
        <div aria-live="polite">
          {preview.state === "ready" ? <TimePreview preview={preview.data} from={from} to={to} />
            : preview.state === "error" ? <><Problem>{preview.message}</Problem><Button onClick={retryPreview}>Try again</Button></>
            : <p className="text-dim">{projects.length && datesOk ? "Working out the time…" : "Choose projects and dates to see your time."}</p>}
        </div>
        {available !== null && available > 0 && (
          <div>
            <HoursInput label="Time you claim" secs={claimed} onChange={(secs) => set({ claim: secs })} />
            <p className="ui-caption mt-1">Up to {duration(available)}. You can claim less, for example if some of it was on something else.</p>
            <p className="ui-caption">This submission uses up the counted time of these projects on these dates, even if you claim less. To keep some for another submission, choose fewer days.</p>
          </div>
        )}
      </section>

      <section className="ui-widget" aria-labelledby="project-title">
        <h2 id="project-title" className="ui-widget-title">Project</h2>
        <label className="rf-field">Title<input className="rf-input" value={title} maxLength={120} onChange={(e) => set({ title: e.target.value })} required /></label>
        <label className="rf-field">What you made<textarea className="rf-input" rows={5} value={description} maxLength={4000} onChange={(e) => set({ description: e.target.value })} required /></label>
        <label className="rf-field">Repository<input className="rf-input" type="url" inputMode="url" placeholder="https://github.com/you/project" value={repo} maxLength={500} onChange={(e) => set({ repo: e.target.value })} required /></label>
        <label className="rf-field">Demo<input className="rf-input" type="url" inputMode="url" placeholder="https://" value={demo} maxLength={500} onChange={(e) => set({ demo: e.target.value })} required /></label>
      </section>

      <section className="ui-widget" aria-labelledby="see-title">
        <h2 id="see-title" className="ui-widget-title">What reviewers will see</h2>
        <ul className="rf-bullets">{REVIEWERS_SEE.map((line) => <li key={line}>{line}</li>)}</ul>
        <p className="ui-caption">Not your code, your prompts, or the names of your other projects. When a reviewer opens this, it shows in your account activity.</p>
        <label className="rf-choice">
          <input type="checkbox" checked={agree} onChange={(e) => setAgree(e.target.checked)} />
          <span><strong>I have read this and want to send it.</strong></span>
        </label>
        {tried && missing.length > 0 && <div className="rf-missing" role="alert"><p>Before sending:</p><ul>{missing.map((m) => <li key={m}>{m}</li>)}</ul></div>}
        <Problem>{error}</Problem>
        <p className="rf-actions">
          <Button type="submit" variant="primary" size="lg" disabled={sending}>{sending ? "Sending…" : editing ? "Send again" : "Send for review"}</Button>
          <AppLink className={buttonClass("ghost", "lg")} href={back} onClick={() => forget(kept)}>Cancel</AppLink>
        </p>
      </section>
    </form>
  );
}

function TimePreview({ preview, from, to }: { preview: Preview; from: string; to: string }) {
  const parts: Part[] = [
    { id: "available", label: "Available", seconds: preview.available_secs, colour: "var(--edit)" },
    { id: "used", label: "Already in another submission", seconds: preview.used_secs, colour: "var(--stripe)" },
  ];
  const secs = new Map(preview.days.map((d) => [d.day, d.secs]));
  const columns = daysBetween(from, to).map((day) => ({ key: day, label: shortDate(day), counted_s: secs.get(day) ?? 0, agent_s: 0 }));
  return (
    <div className="rf-preview">
      <dl className="rf-figures">
        <div><dt>Counted</dt><dd>{duration(preview.counted_secs)}</dd></div>
        <div><dt><i aria-hidden="true" className="swatch" style={{ background: "var(--stripe)" }} />Already used</dt><dd>{duration(preview.used_secs)}</dd></div>
        <div><dt><i aria-hidden="true" className="swatch" style={{ background: "var(--edit)" }} />Available</dt><dd>{duration(preview.available_secs)}</dd></div>
      </dl>
      {preview.counted_secs > 0 && <SplitBar parts={parts} />}
      <DayColumns columns={columns} label="Counted time by day" agent={false} />
    </div>
  );
}

// The leads' page: name, second look, appeals, which checks run and the saved replies. One Save for all of it.
import { useState, type FormEvent } from "react";
import { Button } from "../ui/Button";
import { PageHead } from "../ui/calm";
import { programPath, useGet, write } from "./api";
import { Loaded, Problem } from "./parts";
import type { Program, Settings } from "./types";
import { useAction } from "./useAction";

const MOST_REPLIES = 20;

export function SettingsView({ program, csrf, refresh }: { program: Program; csrf: string; refresh: () => Promise<void> }) {
  const path = `${programPath(program.slug)}/settings`;
  const [load, reload] = useGet<Settings>(path);
  return <Loaded load={load} retry={reload}>{(settings) => <Form initial={settings} path={path} csrf={csrf} refresh={refresh} />}</Loaded>;
}

function Form({ initial, path, csrf, refresh }: { initial: Settings; path: string; csrf: string; refresh: () => Promise<void> }) {
  const [s, setS] = useState(initial);
  const [saved, setSaved] = useState(false);
  const { busy, error, run } = useAction();
  const set = (patch: Partial<Settings>) => {
    setS((old) => ({ ...old, ...patch }));
    setSaved(false);
  };
  const reply = (i: number, patch: object) => set({ replies: s.replies.map((r, at) => (at === i ? { ...r, ...patch } : r)) });
  const number = (key: "second_look_hours" | "second_look_one_in" | "appeal_days", label: string, min: number, max: number) => (
    <label className="rf-field pr-fit">{label}<input className="rf-input" name={key} type="number" required min={min} max={max} value={s[key]} onChange={(e) => set({ [key]: Number(e.target.value) })} /></label>
  );
  const submit = (event: FormEvent) => {
    event.preventDefault();
    void run(async () => {
      const { name, about, second_look, second_look_hours, second_look_one_in, appeal_days } = s;
      await write(path, csrf, {
        name: name.trim(), about: about.trim(), second_look, second_look_hours, second_look_one_in, appeal_days,
        checks_off: s.checks.filter((c) => !c.on).map((c) => c.id), replies: s.replies,
      });
      setSaved(true);
      await refresh();
    });
  };
  return (
    <form className="rf-page" onSubmit={submit}>
      <PageHead title="Checks & replies" line={s.verified ? "Verified program" : "Not verified"} />

      <section className="ui-widget" aria-labelledby="program-title">
        <h2 id="program-title" className="ui-widget-title">Program</h2>
        <label className="rf-field">Name<input className="rf-input" name="name" required maxLength={80} value={s.name} onChange={(e) => set({ name: e.target.value })} /></label>
        <label className="rf-field">About<textarea className="rf-input" name="about" rows={2} maxLength={1000} value={s.about} onChange={(e) => set({ about: e.target.value })} /></label>
        <label className="rf-check"><input type="checkbox" name="second_look" role="switch" checked={s.second_look} onChange={(e) => set({ second_look: e.target.checked })} />A second reviewer confirms some decisions</label>
        {s.second_look && <>
          <div className="rf-row">
            {number("second_look_hours", "Every approval from, hours", 1, 10000)}
            {number("second_look_one_in", "One in this many others", 0, 1000)}
          </div>
          <p className="ui-caption">Every "not accepted" is confirmed too. 0 picks none of the others.</p>
        </>}
        <div className="rf-row">{number("appeal_days", "Days to appeal", 0, 365)}</div>
      </section>

      <section className="ui-widget" aria-labelledby="checks-title">
        <div className="ui-widget-head">
          <h2 id="checks-title" className="ui-widget-title">Checks</h2>
          <p className="ui-widget-hint">A check only informs. A person decides</p>
        </div>
        <ul className="rf-plain">
          {s.checks.map((c) => (
            <li key={c.id}>
              <label className="rf-check">
                <input type="checkbox" name={`check-${c.id}`} role="switch" checked={c.on} onChange={(e) => set({ checks: s.checks.map((o) => (o.id === c.id ? { ...o, on: e.target.checked } : o)) })} />
                <span>{c.title}<span className="ui-caption block">{c.explanation}</span></span>
              </label>
            </li>
          ))}
        </ul>
      </section>

      <section className="ui-widget" aria-labelledby="replies-title">
        <div className="ui-widget-head">
          <h2 id="replies-title" className="ui-widget-title">Saved replies</h2>
          <p className="ui-widget-hint">Reviewers insert these into the message</p>
        </div>
        {s.replies.map((r, i) => (
          <fieldset key={i} className="pr-reply">
            <legend className="sr-only">Reply {i + 1}</legend>
            <label className="rf-field">Name<input className="rf-input" name={`reply-${i + 1}-name`} required maxLength={40} value={r.name} onChange={(e) => reply(i, { name: e.target.value })} /></label>
            <label className="rf-field">Text<textarea className="rf-input" name={`reply-${i + 1}-text`} required rows={3} maxLength={2000} value={r.text} onChange={(e) => reply(i, { text: e.target.value })} /></label>
            <p><Button size="sm" variant="ghost" aria-label={`Remove reply ${r.name || i + 1}`} onClick={() => set({ replies: s.replies.filter((_, at) => at !== i) })}>Remove</Button></p>
          </fieldset>
        ))}
        <p><Button disabled={s.replies.length >= MOST_REPLIES} onClick={() => set({ replies: [...s.replies, { name: "", text: "" }] })}>Add a reply</Button></p>
      </section>

      <div className="pr-save">
        <Button type="submit" variant="primary" size="lg" disabled={busy}>{busy ? "Saving…" : "Save"}</Button>
        <p role="status" className="ui-caption">{saved ? "Saved." : ""}</p>
        <Problem>{error}</Problem>
      </div>
    </form>
  );
}

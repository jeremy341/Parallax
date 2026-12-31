// A project's badge: off until made here. Anyone with its address can see the counted hours.
import { useState, type FormEvent } from "react";
import { change, said, useOwn } from "./own";
import { Button } from "./ui/Button";
import { Widget } from "./ui/Widget";

interface Badge { project: string; label: string; url: string }

export function BadgeSettings({ project, csrf }: { project: string; csrf: string }) {
  const { data, failed, reload } = useOwn<{ badges: Badge[] }>("/api/app/badges");
  const [problem, setProblem] = useState("");
  const badge = data?.badges.find(b => b.project === project);

  async function send(path: string, body: object) {
    setProblem("");
    try {
      await change(path, { project, csrf, ...body });
      reload();
    } catch (error) {
      setProblem(said(error));
    }
  }

  function make(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    void send("/api/app/badges", { label: new FormData(event.currentTarget).get("label") });
  }

  return (
    <Widget title="Badge" meta="A small picture of this project's counted hours, for a README. Off unless you make one. Anyone who has its address can see it.">
      {failed ? <p className="ui-caption" role="alert">Couldn't load the badge.</p> : !data ? <p className="ui-caption">Loading…</p> : badge ? (
        <div className="grid justify-items-start gap-2">
          <img src={badge.url} alt={`${badge.label} badge`} height={20} />
          <label className="grid w-full gap-1"><span className="ui-caption">Markdown</span>
            <input className="ui-control w-full ui-mono" readOnly value={`![${badge.label}](${badge.url})`} onFocus={event => event.currentTarget.select()} />
          </label>
          <Button size="sm" onClick={() => void send("/api/app/badges/delete", {})}>Turn off</Button>
          <p className="ui-caption">Turning it off ends the address. A copy a browser or image proxy already holds can be shown for five more minutes, sometimes longer.</p>
        </div>
      ) : (
        <form className="flex flex-wrap items-end gap-2" onSubmit={make}>
          <label className="grid gap-1"><span className="ui-caption">Label</span>
            <input name="label" className="ui-control" maxLength={40} placeholder="coding time" />
          </label>
          <Button type="submit">Make badge</Button>
        </form>
      )}
      {problem && <p className="ui-caption mt-2" role="alert">{problem}</p>}
    </Widget>
  );
}

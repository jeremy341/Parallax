// Coding goals on Today: a daily or weekly target, measured against the same counted time the page shows.
import { useEffect, useRef, useState, type FormEvent } from "react";
import { isDemo, useMe } from "./api";
import { duration } from "./format";
import { change, said, useOwn } from "./own";
import { Button } from "./ui/Button";
import { Widget } from "./ui/Widget";

interface Goal { id: number; period: "day" | "week"; project: string | null; target_s: number; done_s: number }
interface Goals { goals: Goal[]; projects: string[]; limit: number }

const sample = (): Goals => ({
  limit: 10,
  projects: [],
  goals: [
    { id: 1, period: "day", project: null, target_s: 4 * 3600, done_s: 2.6 * 3600 },
    { id: 2, period: "week", project: null, target_s: 20 * 3600, done_s: 14 * 3600 },
  ],
});

const name = (goal: Goal) => `${goal.period === "day" ? "Today" : "This week"} · ${goal.project ?? "all projects"}`;

/** `at`: when the figures beside it were read. The goals are read again with them. */
export function GoalsWidget({ at }: { at?: number }) {
  const { data, failed, reload } = useOwn<Goals>("/api/app/goals", sample);
  const first = useRef(at);
  useEffect(() => {
    if (at !== first.current) reload();
  }, [at, reload]);
  const me = useMe(!isDemo());
  const csrf = me.state === "ready" ? me.data.csrf : "";
  const [editing, setEditing] = useState(false);
  const [problem, setProblem] = useState("");

  async function send(path: string, body: object) {
    setProblem("");
    try {
      await change(path, { ...body, csrf });
      reload();
    } catch (error) {
      setProblem(said(error));
    }
  }

  function add(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    void send("/api/app/goals", {
      period: form.get("period"),
      project: form.get("project") || null,
      target_minutes: Math.round(Number(form.get("hours")) * 60),
    });
  }

  if (!data) return failed ? <Widget title="Goals"><p className="ui-caption" role="alert">Couldn't load your goals.</p></Widget> : null;
  return (
    <Widget
      title="Goals"
      meta="Only you see these. Weeks start on a Monday."
      actions={csrf && <Button size="sm" variant="ghost" aria-expanded={editing} onClick={() => setEditing(!editing)}>{editing ? "Done" : "Edit"}</Button>}
    >
      {data.goals.length === 0 ? <p className="text-dim">No goals set.</p> : (
        <ul className="series">
          {data.goals.map(goal => (
            <li key={goal.id}>
              <span className="series-name">
                {name(goal)}
                <small>{goal.done_s >= goal.target_s ? "Reached" : `${duration(goal.target_s - goal.done_s)} to go`} · target {duration(goal.target_s)}</small>
              </span>
              <span className="series-track" role="progressbar" aria-label={name(goal)} aria-valuemin={0} aria-valuemax={goal.target_s} aria-valuenow={Math.round(Math.min(goal.done_s, goal.target_s))}>
                <i style={{ width: `${Math.min(100, (goal.done_s / goal.target_s) * 100)}%` }} />
              </span>
              <span className="series-value">
                {editing ? <Button size="sm" variant="ghost" aria-label={`Remove goal: ${name(goal)}`} onClick={() => void send("/api/app/goals/delete", { id: goal.id })}>Remove</Button> : duration(goal.done_s)}
              </span>
            </li>
          ))}
        </ul>
      )}
      {editing && data.goals.length < data.limit && (
        <form className="mt-3 flex flex-wrap items-end gap-2" onSubmit={add}>
          <label className="grid gap-1"><span className="ui-caption">Every</span>
            <select name="period" className="ui-control"><option value="day">Day</option><option value="week">Week</option></select>
          </label>
          <label className="grid min-w-0 gap-1"><span className="ui-caption">For</span>
            <select name="project" className="ui-control max-w-[220px]">
              <option value="">All projects</option>
              {data.projects.map(project => <option key={project} value={project}>{project}</option>)}
            </select>
          </label>
          <label className="grid gap-1"><span className="ui-caption">Hours</span>
            <input name="hours" type="number" min="0.25" max="168" step="0.25" defaultValue="2" required className="ui-control w-24" />
          </label>
          <Button type="submit" variant="primary">Set goal</Button>
        </form>
      )}
      {problem && <p className="ui-caption mt-2" role="alert">{problem}</p>}
    </Widget>
  );
}

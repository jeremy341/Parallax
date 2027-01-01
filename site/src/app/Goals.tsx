// Coding goals on Today: a daily, weekly or monthly target measured against the same counted time the page shows, and
// how past periods went.
import { useEffect, useRef, useState, type FormEvent } from "react";
import { isDemo, useLoad, useMe } from "./api";
import { duration } from "./format";
import {
  DAY_NAMES, daysOffText, goalName, historySummary, MAX_HOURS, periodLabel, RESULT_WORDS,
  type GoalHistory, type GoalList, type GoalPeriod, type GoalResult,
} from "./goal-rules";
import { change, said, useOwn } from "./own";
import { sampleGoalHistory, sampleGoals } from "./sample";
import { Button } from "./ui/Button";
import { MultiSelect } from "./ui/MultiSelect";
import { Widget } from "./ui/Widget";

/** `at`: when the figures beside it were read. The goals are read again with them. */
export function GoalsWidget({ at }: { at?: number }) {
  const { data, failed, reload } = useOwn<GoalList>("/api/app/goals", sampleGoals);
  const first = useRef(at);
  useEffect(() => {
    if (at !== first.current) reload();
  }, [at, reload]);
  const me = useMe(!isDemo());
  const csrf = me.state === "ready" ? me.data.csrf : "";
  const [editing, setEditing] = useState(false);
  const [history, setHistory] = useState(false);
  const [changed, setChanged] = useState(0);
  const [problem, setProblem] = useState("");

  async function send(path: string, body: object) {
    setProblem("");
    try {
      await change(path, { ...body, csrf });
      reload();
      setChanged((n) => n + 1);
      return true;
    } catch (error) {
      setProblem(said(error));
      return false;
    }
  }

  if (!data) return failed ? <Widget title="Goals"><p className="ui-caption" role="alert">Couldn't load your goals.</p></Widget> : null;
  return (
    <Widget
      title="Goals"
      meta="Only you see these. Weeks start on a Monday."
      actions={
        <div className="flex gap-1">
          {data.goals.length > 0 && <Button size="sm" variant="ghost" aria-expanded={history} onClick={() => setHistory(!history)}>History</Button>}
          {(csrf || isDemo()) && <Button size="sm" variant="ghost" aria-expanded={editing} onClick={() => setEditing(!editing)}>{editing ? "Done" : "Edit"}</Button>}
        </div>
      }
    >
      {data.goals.length === 0 ? <p className="text-dim">No goals set.</p> : (
        <ul className="series">
          {data.goals.map((goal) => {
            const reached = goal.done_s >= goal.target_s;
            const state = goal.off_today ? "Day off today" : reached ? "Reached" : `${duration(goal.target_s - goal.done_s)} to go`;
            return (
              <li key={goal.id}>
                <span className="series-name">
                  {goalName(goal)}
                  <small>{[state, `target ${duration(goal.target_s)}`, daysOffText(goal.days_off)].filter(Boolean).join(" · ")}</small>
                </span>
                <span className="series-track" role="progressbar" aria-label={goalName(goal)} aria-valuemin={0} aria-valuemax={goal.target_s} aria-valuenow={Math.round(Math.min(goal.done_s, goal.target_s))}>
                  <i style={{ width: `${Math.min(100, (goal.done_s / goal.target_s) * 100)}%` }} />
                </span>
                <span className="series-value">
                  {editing ? <Button size="sm" variant="ghost" aria-label={`Remove goal: ${goalName(goal)}`} onClick={() => void send("/api/app/goals/delete", { id: goal.id })}>Remove</Button> : duration(goal.done_s)}
                </span>
              </li>
            );
          })}
        </ul>
      )}
      {editing && <GoalForm data={data} save={(body) => send("/api/app/goals", body)} />}
      {problem && <p className="ui-caption mt-2" role="alert">{problem}</p>}
      {history && data.goals.length > 0 && <History key={changed} />}
    </Widget>
  );
}

function GoalForm({ data, save }: { data: GoalList; save: (body: object) => Promise<boolean> }) {
  const [period, setPeriod] = useState<GoalPeriod>("day");
  const [languages, setLanguages] = useState<string[]>([]);
  const [daysOff, setDaysOff] = useState<number[]>([]);
  if (data.goals.length >= data.limit) return <p className="ui-caption mt-3">You have {data.limit} goals. Remove one to add another.</p>;

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    void save({
      period,
      project: form.get("project") || null,
      languages,
      ...(period === "day" && { days_off: daysOff }),
      target_minutes: Math.round(Number(form.get("hours")) * 60),
    });
  }

  return (
    <form className="mt-3 grid gap-3" onSubmit={submit}>
      <div className="flex flex-wrap items-end gap-2">
        <label className="grid gap-1"><span className="ui-caption">Every</span>
          <select name="period" className="ui-control" value={period} onChange={(e) => setPeriod(e.target.value as GoalPeriod)}>
            <option value="day">Day</option><option value="week">Week</option><option value="month">Month</option>
          </select>
        </label>
        <label className="grid min-w-0 gap-1"><span className="ui-caption">For</span>
          <select name="project" className="ui-control max-w-[220px]">
            <option value="">All projects</option>
            {data.projects.map((project) => <option key={project} value={project}>{project}</option>)}
          </select>
        </label>
        {data.languages.length > 0 && (
          <div className="grid min-w-0 gap-1"><span className="ui-caption" aria-hidden="true">Only in</span>
            <MultiSelect label="Language" choices={data.languages.map((l) => ({ value: l, label: l }))} selected={languages} onChange={(next) => setLanguages(next.slice(0, 10))} />
          </div>
        )}
        <label className="grid gap-1"><span className="ui-caption">Hours</span>
          <input name="hours" type="number" min="0.25" max={MAX_HOURS[period]} step="0.25" defaultValue="2" required className="ui-control w-24" />
        </label>
        <Button type="submit" variant="primary">Set goal</Button>
      </div>
      {period === "day" && (
        <fieldset className="flex flex-wrap items-center gap-x-3 gap-y-1 border-0 p-0">
          <legend className="ui-caption mb-1">Days off</legend>
          {DAY_NAMES.map((name, i) => (
            <label key={name} className="inline-flex min-h-8 items-center gap-1.5">
              <input type="checkbox" checked={daysOff.includes(i + 1)} onChange={(e) => setDaysOff(e.target.checked ? [...daysOff, i + 1].sort() : daysOff.filter((d) => d !== i + 1))} />
              {name}
            </label>
          ))}
        </fieldset>
      )}
      <p className="ui-caption">
        The same period, project and languages again changes that goal. Language goals count only time an editor plugin
        named a language for.
      </p>
    </form>
  );
}

const GLYPHS: Record<GoalResult, string> = { hit: "✓", miss: "✕", off: "–" };

function History() {
  const load = useLoad<GoalHistory>("/api/app/goals/history", sampleGoalHistory);
  if (load.state === "loading") return <p className="ui-caption mt-4" role="status">Loading history</p>;
  if (load.state !== "ready") return <p className="ui-caption mt-4" role="alert">Couldn't load the history.</p>;
  return (
    <section className="mt-4 grid gap-3 border-t border-line pt-3" aria-label="Goal history">
      <p className="goal-key ui-caption">
        {(["hit", "miss", "off"] as const).map((result) => (
          <span key={result}><i className="goal-mark" data-result={result} aria-hidden="true">{GLYPHS[result]}</i>{RESULT_WORDS[result]}</span>
        ))}
        <span>Past periods are measured against the goal as it is set now.</span>
      </p>
      {load.data.goals.map((goal) => (
        <div key={goal.id} className="grid gap-1">
          <p className="font-medium">
            {goalName(goal).replace(/^(Today|This week|This month)/, goal.period === "day" ? "Each day" : goal.period === "week" ? "Each week" : "Each month")}
            <span className="ui-caption font-normal"> · {goal.periods.length ? historySummary(goal.periods) : "no finished period yet"}</span>
          </p>
          {goal.periods.length > 0 && (
            <ol className="goal-past">
              {goal.periods.map((p) => {
                const text = `${periodLabel(goal.period, p.from)}: ${RESULT_WORDS[p.result]}, ${duration(p.done_s)}`;
                return (
                  <li key={p.from} title={text}>
                    <span className="goal-mark" data-result={p.result} aria-hidden="true">{GLYPHS[p.result]}</span>
                    <span className="sr-only">{text}</span>
                  </li>
                );
              })}
            </ol>
          )}
        </div>
      ))}
    </section>
  );
}

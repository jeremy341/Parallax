// Two private cards on Habits: the longest unbroken stretches in the range, and levels with dated milestones.
import { useLoad } from "./api";
import { duration, shortDate } from "./format";
import { levelProgress, milestoneName, milestoneSoFar, type Focus, type Level, type Levels } from "./levels";
import { sampleFocus, sampleLevels } from "./sample";
import { Facts, SeriesList } from "./ui/calm";
import { Skeleton } from "./ui/Skeleton";
import { Widget } from "./ui/Widget";

const dated = (date: string) => `${shortDate(date)}, ${date.slice(0, 4)}`;

function Pending({ title, failed }: { title: string; failed: boolean }) {
  return (
    <Widget title={title}>
      {failed ? <p className="ui-caption" role="alert">Couldn't load this. Reload the page to try again.</p> : <><p className="sr-only" role="status">Loading</p><Skeleton className="h-24" /></>}
    </Widget>
  );
}

export function FocusStretches({ from, to }: { from: string; to: string }) {
  const load = useLoad<Focus>(`/api/app/focus?from=${from}&to=${to}`, sampleFocus);
  const title = "Longest focus stretches";
  if (load.state !== "ready") return <Pending title={title} failed={load.state !== "loading"} />;
  const { longest, over_25_min, average_over_25_min_s } = load.data;
  return (
    <Widget title={title} meta="Unbroken counted time in this range. A gap under 2 minutes does not break a stretch. The filters do not apply.">
      {longest.length === 0 ? <p className="text-dim">No counted time in this range.</p> : (
        <div className="grid gap-3">
          <Facts
            items={[
              { label: "Longer than 25 minutes", value: String(over_25_min) },
              average_over_25_min_s === null
                ? { label: "Their average", value: "None", missing: true }
                : { label: "Their average", value: duration(average_over_25_min_s) },
            ]}
          />
          <SeriesList empty="" rows={longest.map((s, i) => ({ key: `${s.date}-${i}`, label: dated(s.date), note: s.project || "No project", value: s.seconds }))} />
        </div>
      )}
    </Widget>
  );
}

function Progress({ name, level }: { name: string; level: Level }) {
  const left = level.next_level_s - level.counted_s;
  const text = `${duration(left)} to level ${level.level + 1}`;
  return (
    <li>
      <span className="series-name">
        {name}
        <small>{level.reached_on ? `Since ${dated(level.reached_on)}` : "From 1 counted hour"} · {text}</small>
      </span>
      <span className="series-track" role="progressbar" aria-label={`${name}, level ${level.level}`} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.floor(levelProgress(level) * 100)} aria-valuetext={text}>
        <i style={{ width: `${levelProgress(level) * 100}%` }} />
      </span>
      <span className="series-value">Level {level.level}</span>
    </li>
  );
}

export function LevelsAndMilestones() {
  const load = useLoad<Levels>("/api/app/levels", sampleLevels);
  const title = "Levels";
  if (load.state !== "ready") return <Pending title={title} failed={load.state !== "loading"} />;
  const { overall, languages, milestones } = load.data;
  return (
    <div className="two-up">
      <Widget title={title} meta="All your counted time, whatever the range. Level n takes n × n hours. Only you see this.">
        <ul className="series">
          <Progress name="Overall" level={overall} />
          {languages.slice(0, 8).map((l) => <Progress key={l.language} name={l.language} level={l} />)}
        </ul>
        {languages.length === 0 && <p className="ui-caption mt-2">Levels per language appear once an editor plugin reports languages.</p>}
      </Widget>
      <Widget title="Milestones" meta="The day each was first reached.">
        <ul className="milestones">
          {milestones.map((m) => (
            <li key={m.id} data-reached={m.reached_on ? "" : undefined}>
              <span aria-hidden="true">{m.reached_on ? "✓" : ""}</span>
              <span>{milestoneName(m)}</span>
              <span>{m.reached_on ? dated(m.reached_on) : milestoneSoFar(m)}</span>
            </li>
          ))}
        </ul>
      </Widget>
    </div>
  );
}

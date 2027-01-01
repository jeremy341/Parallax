// A week beside the one before: counted time, days, the best day, the top project, goals and the streak. Past weeks
// are reached from here, and each day opens. Only for its owner.
import { useRef } from "react";
import { Gate, navigateWithinApp, Shell } from "./Shell";
import { dashboardHref, replayHref, useLoad, useLocation, weekHref } from "./api";
import { fromIso, iso } from "./analytics";
import { duration, shortDate } from "./format";
import { daysOffText, scopeText } from "./goal-rules";
import { sampleWeek } from "./sample";
import { emptySplit, groupOf, splitOf, splitParts } from "./split";
import { weekNotes } from "./week";
import type { Week, WeekSum } from "./types";
import { Facts, GroupKey, PageHead, SplitRows, SplitWithKey, type Fact } from "./ui/calm";
import { buttonClass } from "./ui/Button";
import { DataTable } from "./ui/DataTable";
import { Icon } from "./ui/icons";
import { Widget } from "./ui/Widget";
import WeekTabs from "./WeekTabs";

const weekday = (date: string) => fromIso(date).toLocaleDateString("en-US", { weekday: "long" });
const dayName = (date: string) => `${weekday(date)}, ${shortDate(date)}`;
const shift = (date: string, days: number) => {
  const d = fromIso(date);
  d.setDate(d.getDate() + days);
  return iso(d);
};

export default function WeekPage() {
  const location = useLocation();
  const asked = new URL(location, "http://parallax.local").searchParams.get("week") ?? "";
  const load = useLoad<Week>(`/api/app/week${asked ? `?week=${encodeURIComponent(asked)}` : ""}`, () => sampleWeek(new URLSearchParams(window.location.search)));
  // Kept so the week controls stay, and keep the keyboard's place, while another week loads.
  const last = useRef<Week>(undefined);
  if (load.state === "ready") last.current = load.data;
  const shown = last.current;
  const earlier = shown?.first_day != null && shown.from > shown.first_day;
  const link = (day: string | undefined, label: React.ReactNode, on: boolean) => on
    ? <a className={buttonClass()} href={weekHref(day, location)} onClick={navigateWithinApp}>{label}</a>
    : <span className={`${buttonClass()} opacity-50`} aria-disabled="true">{label}</span>;

  return (
    <Shell>
      <div className="grid min-w-0 gap-3">
        <WeekTabs current="week" />
        <PageHead title="Week" line={shown ? `${shortDate(shown.from)} to ${shortDate(shown.to)}, ${shown.to.slice(0, 4)}` : undefined}>
          Only you see this. Weeks start on a Monday{shown ? `, in ${shown.timezone} time` : ""}.
        </PageHead>
        {shown && (
          <nav className="flex flex-wrap items-center gap-2" aria-label="Weeks">
            {link(shift(shown.from, -7), <><Icon name="left" /> Week before</>, earlier)}
            {link(shift(shown.from, 7), <>Week after <Icon name="right" /></>, !shown.running)}
            {!shown.running && link(undefined, "This week", true)}
          </nav>
        )}
        <Gate load={load}>{(week) => <Recap week={week} />}</Gate>
      </div>
    </Shell>
  );
}

function Recap({ week }: { week: Week }) {
  const location = useLocation();
  const { total, running } = week;
  const split = emptySplit();
  for (const day of week.days) for (const k of day.kinds) split[groupOf(k.kind)] += k.seconds;
  const facts: Fact[] = [
    { label: "Days worked", value: `${total.days_worked} of ${week.compared_days}`, note: running ? "so far" : undefined },
    total.best
      ? { label: "Best day", value: weekday(total.best.date), note: duration(total.best.counted_s) }
      : { label: "Best day", value: "None", missing: true },
    total.top
      ? { label: "Top project", value: <span title={total.top.project}>{total.top.project}</span>, note: duration(total.top.counted_s) }
      : { label: "Top project", value: total.counted_s > 0 ? "No project named" : "None", missing: true },
    { label: running ? "Days in a row" : "Days in a row at its end", value: String(week.streak), note: "of 15 minutes or more" },
  ];
  const rows = week.days.filter((d) => d.date <= week.today).map((d) => ({
    key: d.date,
    seconds: d.counted_s,
    split: splitOf(d.kinds.map((k) => ({ kind: k.kind, seconds: k.seconds }))),
    name: <a className="ui-link" href={replayHref(d.date, location)} onClick={navigateWithinApp}>{dayName(d.date)}</a>,
  }));

  return <>
    <section className="hero-card" aria-label={running ? "This week" : "That week"}>
      <div className="hero-main">
        <p className="hero-label">{running ? "Counted this week, so far" : "Counted that week"}</p>
        <p className="hero-total">{duration(total.counted_s)}</p>
        {total.counted_s > 0
          ? <SplitWithKey label="Counted time by activity" parts={splitParts(split)} />
          : <p className="ui-caption">{week.first_day ? "No counted time in this week." : "Nothing has been counted yet."}</p>}
      </div>
      <Facts items={facts} />
    </section>
    <Comparison week={week} />
    <Widget title="Days" meta="Open a day to see its stretches.">
      {total.counted_s > 0 && <GroupKey rows={rows} />}
      <SplitRows rows={rows} label="Days of the week by counted time" />
    </Widget>
    <Goals week={week} />
  </>;
}

function Comparison({ week }: { week: Week }) {
  const { previous, total, running } = week;
  const notes = weekNotes(week);
  const day = (d: WeekSum["best"]) => (d ? `${weekday(d.date)}, ${duration(d.counted_s)}` : "None");
  const top = (t: WeekSum["top"]) => (t ? `${t.project}, ${duration(t.counted_s)}` : "None");
  return (
    <Widget title="Against the week before">
      {notes.map((note) => <p key={note} className="ui-caption">{note}</p>)}
      {previous && (
        <DataTable caption="This week against the week before" dense>
          <thead>
            <tr><th scope="col"><span className="sr-only">Measure</span></th><th scope="col">{running ? "This week" : "That week"}</th><th scope="col">Week before</th></tr>
          </thead>
          <tbody>
            <tr><th scope="row">Counted</th><td>{duration(total.counted_s)}</td><td>{duration(previous.counted_s)}</td></tr>
            <tr><th scope="row">Days worked</th><td>{total.days_worked}</td><td>{previous.days_worked}</td></tr>
            <tr><th scope="row">Best day</th><td>{day(total.best)}</td><td>{day(previous.best)}</td></tr>
            <tr><th scope="row">Top project</th><td className="break-all">{top(total.top)}</td><td className="break-all">{top(previous.top)}</td></tr>
          </tbody>
        </DataTable>
      )}
    </Widget>
  );
}

function Goals({ week }: { week: Week }) {
  const location = useLocation();
  const { goals, later_goals, running, compared_days } = week;
  const later = later_goals === 1 ? "1 goal was" : `${later_goals} goals were`;
  return (
    <Widget title="Goals" meta={goals.length ? "Measured against each goal as it is set now. Earlier targets aren’t kept." : undefined}>
      {goals.length === 0 ? (
        <p className="text-dim">
          {later_goals ? `${later} set after this week, so there is nothing to measure it against.` : <>No goals set. <a className="ui-link" href={dashboardHref(location)} onClick={navigateWithinApp}>Set one on Today.</a></>}
        </p>
      ) : (
        <ul className="series">
          {goals.map((goal) => {
            const daily = goal.period === "day";
            const done = daily ? goal.reached_days : goal.done_s;
            // Days off are not asked of a daily goal.
            const of = daily ? compared_days - goal.off_days : goal.target_s;
            const name = `${daily ? "Each day" : "The week"} · ${scopeText(goal)}`;
            const value = !daily ? duration(done) : of === 0 ? "Days off" : `${done} of ${of}`;
            return (
              <li key={goal.id}>
                <span className="series-name">
                  {name}
                  <small>
                    {daily ? `Days with ${duration(goal.target_s)} or more` : `Target ${duration(goal.target_s)}`}
                    {goal.days_off.length > 0 && ` · ${daysOffText(goal.days_off)}`}
                    {!daily && running && (done >= of ? " · reached" : ` · ${duration(of - done)} to go`)}
                    {goal.made && ` · set on ${weekday(goal.made)} ${running ? "this" : "that"} week`}
                  </small>
                </span>
                <span className="series-track" role="progressbar" aria-label={name} aria-valuemin={0} aria-valuemax={of || 1} aria-valuenow={Math.round(Math.min(done, of))} aria-valuetext={daily && of ? `${value} days` : value}>
                  <i style={{ width: `${of ? Math.min(100, (done / of) * 100) : 0}%` }} />
                </span>
                <span className="series-value">{value}</span>
              </li>
            );
          })}
        </ul>
      )}
      {goals.length > 0 && later_goals > 0 && <p className="ui-caption mt-2">{later} set after this week and {later_goals === 1 ? "is" : "are"} left out.</p>}
    </Widget>
  );
}

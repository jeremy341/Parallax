// "Today" for the signed-in dashboard: the counted total on the orange field, then activity aligned on one clock,
// with counted time separate from agent runtime.
import { useMemo } from "react";
import { fromIso, USUAL_WEEKS, usualDay } from "./analytics";
import { projectHref } from "./api";
import { ActivityTimeline } from "./ActivityTimeline";
import { CountedToday } from "./CountedToday";
import { activityClock, activityWindows, countedBreakdown, secondsIn } from "./activity";
import { HourChart } from "./today/HourChart";
import { usualDayFromDays } from "./today/usual-day";
import { COLOURS, duration, shortDate } from "./format";
import { BarList } from "./parts";
import type { Dashboard } from "./types";
import { EmptyState } from "./ui/EmptyState";
import { PageHero } from "./ui/Hero";
import { Icon } from "./ui/icons";
import { Widget } from "./ui/Widget";
import "./today/today.css";

/** A date like "Saturday, December 26". */
const longDate = (date: string) => fromIso(date).toLocaleDateString("en-US", { weekday: "long", month: "long", day: "numeric" });

export default function DayView({ data }: { data: Dashboard }) {
  const detail = data.today_detail;
  const projects = detail?.projects;
  const { breakdown, overlap } = useMemo(() => {
    const hours = activityClock(detail).hours;
    return {
      breakdown: countedBreakdown(data.today_spans, hours),
      overlap: activityWindows(data.today_spans, hours, detail?.you, detail?.agent).overlap,
    };
  }, [data.today_spans, detail]);
  const hasCountedTime = data.today.counted_s > 0;
  const hasTodayActivity = data.today.counted_s > 0 || data.today.agent_s > 0 || data.today_spans.length > 0;

  const overlapSeconds = overlap === undefined ? undefined : secondsIn(overlap);
  const history = data.history;
  const usual = history === undefined ? usualDayFromDays(data.days, data.today.date) : usualDay(history, data.today.date);
  const difference = Math.floor(data.today.counted_s / 60) - (usual.weeks > 0 ? Math.floor(usual.average_s / 60) : 0);
  const streak = data.streak_days;

  return (
    <div className="grid min-w-0 gap-5">
      <PageHero mark={!hasTodayActivity} className="today-hero">
        <div className={hasTodayActivity ? "today-hero-grid" : "today-hero-empty"}>
          <div className="min-w-0">
            <p className="today-hero-date">{longDate(data.today.date)}</p>
            {hasCountedTime ? (
              <h1 className="today-hero-total"><span className="today-hero-figure">{duration(data.today.counted_s)}</span> <span className="today-hero-unit">counted today</span></h1>
            ) : (
              <>
                <h1 className="hero-title">Nothing counted yet today</h1>
                <p className="hero-line">Install Parallax, then start a project to begin counting activity.</p>
                <a className="hero-btn mt-5" href="/docs/install/">Get started with Parallax <span aria-hidden="true">→</span></a>
              </>
            )}
            {hasTodayActivity && (
              <div className="today-hero-agent">
                <p><i aria-hidden="true" className="today-hero-hatch" /><b>{duration(data.today.agent_s)}</b> agent runtime, not added</p>
                <p className="today-hero-overlap">{overlapSeconds === undefined ? "Time counted while an agent ran is not reported" : `${duration(overlapSeconds)} counted while an agent ran, already in the total`}</p>
              </div>
            )}
            {(streak > 0 || (hasCountedTime && usual.weeks > 0)) && (
              <div className="hero-pills" aria-label="Today at a glance">
                {streak > 0 && <span className="hero-pill">{streak} {streak === 1 ? "day" : "days"} in a row</span>}
                {usual.weeks > 0 && <span className="hero-pill hero-pill-line">{difference === 0 ? "About your usual day so far" : `${duration(Math.abs(difference) * 60)} ${difference > 0 ? "more" : "less"} than usual so far`}</span>}
              </div>
            )}
          </div>
          {hasTodayActivity && <HourChart spans={data.today_spans} detail={detail} />}
        </div>
      </PageHero>

      {hasCountedTime && <CountedToday daily={data.today.counted_s} breakdown={breakdown} />}

      <Widget title="Activity timeline" meta="One clock for your work and your agents." className="today-timeline-widget">
        <ActivityTimeline spans={data.today_spans} detail={detail} agentTotal={data.today.agent_s} countedTotal={data.today.counted_s} />
      </Widget>

      <Widget title="Projects today" meta={projects?.length ? "How your counted time was allocated today." : undefined}>
        {projects === undefined ? (
          <EmptyState title="Project breakdown unavailable" text="This server version does not report today's project details." />
        ) : projects.length === 0 ? (
          <EmptyState title="No projects counted today" />
        ) : (
          <ul className="activity-projects" aria-label="Projects ranked by counted time">
            {projects.map((p) => (
              <li key={p.name} className="activity-project">
                <div className="activity-project-info">
                  {p.name && p.linkable !== false ? (
                    <a href={projectHref(p.name)} className="truncate underline-offset-4 hover:underline focus-visible:underline" title={p.name}>{p.name}</a>
                  ) : (
                    <span className="truncate text-dim" title={p.name || undefined}>{p.name || "Unassigned"}</span>
                  )}
                  {p.repo_url && <a href={p.repo_url} className="activity-project-repo" target="_blank" rel="noopener noreferrer" aria-label={`Open ${p.repo_suggested === false ? "repository" : "suggested repository"} for ${p.name} in a new tab`} title={p.repo_suggested === false ? "Repository" : "Suggested repository"}><Icon name="external" /></a>}
                </div>
                <b className="activity-project-time">{duration(p.seconds)}</b>
                <span className="activity-project-track" aria-hidden="true"><i style={{ width: `${Math.min(100, (p.seconds / Math.max(1, data.today.counted_s)) * 100)}%` }} /></span>
              </li>
            ))}
          </ul>
        )}
      </Widget>

      <Usual data={data} />
    </div>
  );
}

/** Today so far beside the usual whole day for this weekday. Two bars on one scale, and a plain sentence. */
function Usual({ data }: { data: Dashboard }) {
  const weekday = fromIso(data.today.date).toLocaleDateString("en-US", { weekday: "long" });
  const title = `Compared with a usual ${weekday}`;
  const history = data.history;
  const { weeks, average_s, since } = history === undefined ? usualDayFromDays(data.days, data.today.date) : usualDay(history, data.today.date);
  if (weeks === 0 || average_s === 0) return null;
  const today = data.today.counted_s;
  // Whole minutes, as the two figures are shown, so that the difference matches what is written beside it.
  const diff = Math.floor(today / 60) - Math.floor(average_s / 60);
  const previous = weeks === 1 ? `previous ${weekday}` : `previous ${weeks} ${weekday}s`;
  return (
    <Widget title={title} meta={diff === 0 ? "About the same as usual so far." : `${duration(Math.abs(diff) * 60)} ${diff > 0 ? "more" : "less"} than usual so far.`}>
      <BarList
        rows={[
          { key: "today", label: "Today so far", seconds: today, color: COLOURS.counted },
          { key: "usual", label: `Usual ${weekday}, whole day`, seconds: average_s, color: "var(--chart-scale-03)" },
        ]}
        empty=""
      />
      <p className="ui-caption mt-3 !text-subtle">
        Today isn't over yet, and the usual figure covers whole days. It is the average counted time of the {previous}, counting any with none.
        {weeks < USUAL_WEEKS && ` Your history starts on ${shortDate(since)}, so only ${weeks} of the last ${USUAL_WEEKS} are used.`}
      </p>
    </Widget>
  );
}

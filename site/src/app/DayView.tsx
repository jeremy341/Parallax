// "Today" for the signed-in dashboard: activity aligned on one clock, with counted time separate from agent runtime.
import { useMemo } from "react";
import { fromIso, USUAL_WEEKS, usualDay } from "./analytics";
import { projectHref } from "./api";
import { ActivityTimeline } from "./ActivityTimeline";
import { AgentToday, CountedToday } from "./CountedToday";
import { activityClock, activityWindows, countedBreakdown, secondsIn, SIGNAL_LANES } from "./activity";
import { usualDayFromDays } from "./today/usual-day";
import { COLOURS, duration, shortDate } from "./format";
import { BarList } from "./parts";
import type { Dashboard } from "./types";
import { EmptyState } from "./ui/EmptyState";
import { Icon } from "./ui/icons";
import { Widget } from "./ui/Widget";
import "./today/today.css";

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

  return (
    <div className="grid min-w-0 gap-5">
      <div className="counted-today-grid">
        {hasCountedTime ? (
          <CountedToday daily={data.today.counted_s} breakdown={breakdown} />
        ) : (
          <Widget title="Nothing counted yet today" className="today-empty-widget">
            <p>Install Parallax, then start a project to begin counting activity.</p>
            <a className="today-empty-link" href="/docs/install/">Get started with Parallax <span aria-hidden="true">→</span></a>
          </Widget>
        )}
        {hasTodayActivity && <AgentToday seconds={data.today.agent_s} overlap={overlap === undefined ? undefined : secondsIn(overlap)} colour={SIGNAL_LANES[1].colour} />}
      </div>

      <Widget title="Today on one clock" meta="Select a segment to see what counted and why. Agent runtime stays separate.">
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

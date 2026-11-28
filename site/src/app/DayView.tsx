// "Today" for the signed-in dashboard: activity aligned on one clock, with counted time separate from agent runtime.
import { useMemo } from "react";
import { fromIso, USUAL_WEEKS, usualDay } from "./analytics";
import { projectHref } from "./api";
import { ActivityTimeline } from "./ActivityTimeline";
import { activityClock, activityWindows, secondsIn } from "./activity";
import { COLOURS, duration, shortDate } from "./format";
import { BarList } from "./parts";
import type { Dashboard } from "./types";
import { EmptyState } from "./ui/EmptyState";
import { Icon } from "./ui/icons";
import { StatTile } from "./ui/StatTile";
import { Widget } from "./ui/Widget";

export default function DayView({ data }: { data: Dashboard }) {
  const detail = data.today_detail;
  const projects = detail?.projects;
  const overlap = useMemo(
    () => activityWindows(data.today_spans, activityClock(detail).hours, detail?.you, detail?.agent).overlap,
    [data.today_spans, detail],
  );

  return (
    <div className="grid min-w-0 gap-3">
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-[1.25fr_1fr_1fr]">
        <StatTile label="Counted today" value={duration(data.today.counted_s)} colour={COLOURS.counted} main />
        <StatTile label="Agent ran" value={duration(data.today.agent_s)} colour={COLOURS.agent} note="Not added to counted time." />
        <StatTile
          label="Counted during an agent run"
          value={overlap === undefined ? "Not reported" : duration(secondsIn(overlap))}
          colour="var(--ink)"
          note="Already included in counted time."
        />
      </div>

      <Widget title="Parallax activity" meta="Compare the lanes on one clock. Hover, tap, or use the arrow keys to inspect 15 minutes.">
        <ActivityTimeline spans={data.today_spans} detail={detail} agentTotal={data.today.agent_s} />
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
  if (history === undefined) {
    return (
      <Widget title={title}>
        <EmptyState title="Not reported" text="The server doesn't send history yet, so there is nothing to compare today with." />
      </Widget>
    );
  }
  const { weeks, average_s, since } = usualDay(history, data.today.date);
  if (weeks === 0 || average_s === 0) {
    return (
      <Widget title={title}>
        <EmptyState title="Not enough history yet" text={`There is no earlier counted time on a ${weekday} to compare with.`} />
      </Widget>
    );
  }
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

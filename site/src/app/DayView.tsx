// "Today" for the signed-in dashboard: four figures, the day in three categories, and the projects.
import { useMemo } from "react";
import { fromIso, USUAL_WEEKS, usualDay } from "./analytics";
import { projectHref } from "./api";
import { DayGraph, splitSeconds } from "./DayGraph";
import { lengthSeconds, segments } from "./day";
import { COLOURS, duration, shortDate } from "./format";
import { BarList } from "./parts";
import { STACK } from "./stack";
import type { Dashboard } from "./types";
import { DataTable } from "./ui/DataTable";
import { EmptyState } from "./ui/EmptyState";
import { StatTile } from "./ui/StatTile";
import { Widget } from "./ui/Widget";
import { useProjectLabel } from "./ProjectIdentity";
import { BucketSummary } from "./BucketSummary";

export default function DayView({ data }: { data: Dashboard }) {
  const projectName = useProjectLabel();
  const detail = data.today_detail;
  const agent = detail?.agent;
  const inferred = useMemo(() => (agent === undefined ? undefined : splitSeconds(segments(data.today_spans, undefined, agent))), [data.today_spans, agent]);
  const buckets = data.today.buckets;
  const seconds = buckets ? { solo: buckets.human_only_s, together: buckets.human_agent_s, agentOnly: buckets.agent_only_s } : inferred;
  const input = detail?.you ?? undefined;
  const projects = detail?.projects;
  const [solo, together, agentOnly] = STACK;

  return (
    <div className="grid min-w-0 gap-3">
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <StatTile
          label="Counted"
          value={duration(data.today.counted_s)}
          colour={COLOURS.counted}
          note={seconds ? undefined : `Agent ran ${duration(data.today.agent_s)}. Not added.`}
        />
        <StatTile label="Of which: you, no agent" value={seconds ? duration(seconds.solo) : "Not reported"} colour={solo.colour} />
        <StatTile label="Of which: agent running" value={seconds ? duration(seconds.together) : "Not reported"} colour={together.colour} />
        <StatTile label="Agent only (not counted)" value={seconds ? duration(seconds.agentOnly) : "Not reported"} colour={agentOnly.colour} />
      </div>

      {buckets && <Widget title="What the recording can tell you" meta={`Observed ${duration(buckets.observed_s)} today.`}><BucketSummary buckets={buckets} /></Widget>}

      <Widget title="Today on one clock" meta="Point at or tap a bar to read that slice of time.">
        <DayGraph counted={data.today_spans} agent={agent} />
        {input !== undefined && (
          <p className="ui-caption mt-2 !text-subtle">
            You had input for {duration(lengthSeconds(input))}. Input is not the same as counted time, and does not show you were watching.
          </p>
        )}
      </Widget>

      <Usual data={data} />

      <Widget title="Projects today">
        {projects === undefined ? (
          <EmptyState title="Not reported" text="The server doesn't send time per project for today yet." />
        ) : projects.length === 0 ? (
          <EmptyState title="No projects counted today" />
        ) : (
          <DataTable caption="Projects today, with counted time and agent runtime">
            <thead>
              <tr>
                <th scope="col">Project</th>
                <th scope="col" className="num">Your counted time</th>
                <th scope="col" className="num">Agent ran</th>
              </tr>
            </thead>
            <tbody>
              {projects.map((p) => (
                <tr key={p.name}>
                  <th scope="row">
                    {p.name ? (
                      <a href={projectHref(p.name)} className="underline underline-offset-4">{projectName(p.name)}</a>
                    ) : (
                      "No project"
                    )}
                  </th>
                  <td className="num">{duration(p.seconds)}</td>
                  <td className="num">{p.agent_s === undefined ? "Not reported" : duration(p.agent_s)}</td>
                </tr>
              ))}
            </tbody>
          </DataTable>
        )}
      </Widget>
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

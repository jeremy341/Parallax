// "Today": the counted total and its split, the facts beside it, the day on one strip, and what it went on.
// Agent runtime is always shown apart and never added.
import { useStatus } from "./ComputerStatus";
import { useMemo, useState } from "react";
import { fromIso, USUAL_WEEKS, usualDay } from "./analytics";
import { projectHref, replayHref } from "./api";
import { navigateWithinApp } from "./Shell";
import { ActivityTimeline } from "./ActivityTimeline";
import { activityClock, countedBreakdown } from "./activity";
import { usualDayFromDays } from "./today/usual-day";
import { duration, shortDate } from "./format";
import { accountsFor, projectSplits, splitOf, splitParts, type GroupId } from "./split";
import { DayStrip } from "./today/DayStrip";
import { GoalsWidget } from "./Goals";
import type { Dashboard } from "./types";
import { Facts, GroupKey, PageHead, SeriesList, SplitRows, SplitWithKey, type Fact } from "./ui/calm";
import { EmptyState } from "./ui/EmptyState";
import { Icon } from "./ui/icons";
import { Widget } from "./ui/Widget";
import { useWindowDays, WindowLabels } from "./WindowKinds";
import "./today/today.css";

/** A date like "Saturday, December 26". */
const longDate = (date: string) => fromIso(date).toLocaleDateString("en-US", { weekday: "long", month: "long", day: "numeric" });

const ESTIMATED = new Set(["typing", "reading"]);
const PART_NOTES: Record<GroupId, string> = {
  edit: "Time in an editor window with evidence that you edited.",
  write: "Estimated from what you typed, with other input in agent windows.",
  read: "Agent replies and documentation. An estimate.",
  term: "Time in a terminal or testing window.",
  gap: "Short joined pauses and short visits to another window.",
  other: "Counted by an older rule, or with no category.",
};

export default function DayView({ data }: { data: Dashboard }) {
  const status = useStatus();
  const detail = data.today_detail;
  const breakdown = useMemo(() => countedBreakdown(data.today_spans, activityClock(detail).hours), [data.today_spans, detail]);
  const split = useMemo(() => splitOf(breakdown.rows.map((r) => ({ kind: r.id, seconds: r.seconds }))), [breakdown]);
  const counted = data.today.counted_s;
  const hasCountedTime = counted > 0;
  const available = breakdown.rows.length > 0 && !breakdown.overlaps;
  const online = data.devices.filter((d) => d.online).length;
  const windows = useWindowDays(data.today.date, data.today.date);

  const history = data.history;
  const usual = history === undefined ? usualDayFromDays(data.days, data.today.date) : usualDay(history, data.today.date);
  const weekday = fromIso(data.today.date).toLocaleDateString("en-US", { weekday: "long" });
  // Whole minutes, as both figures are shown, so the difference matches what is written beside it.
  const difference = Math.floor(counted / 60) - Math.floor(usual.average_s / 60);
  const hasUsual = usual.weeks > 0 && usual.average_s > 0;

  const facts: Fact[] = [
    { label: "Agent runtime", value: duration(data.today.agent_s), note: "not added" },
    hasUsual
      ? {
          label: `Usual ${weekday}`,
          value: duration(usual.average_s),
          note: (
            <span title={`The average counted time of the previous ${usual.weeks === 1 ? weekday : `${usual.weeks} ${weekday}s`}, counting any with none. Today isn't over yet.${usual.weeks < USUAL_WEEKS ? ` Your history starts on ${shortDate(usual.since)}, so only ${usual.weeks} of the last ${USUAL_WEEKS} are used.` : ""}`}>
              {difference === 0 ? "about the same so far" : `${duration(Math.abs(difference) * 60)} ${difference > 0 ? "over" : "under"} so far`}
            </span>
          ),
        }
      : { label: `Usual ${weekday}`, value: "Not enough history", missing: true },
    { label: "Last 7 days", value: duration(data.week.counted_s), note: "counted" },
    { label: "Days in a row", value: String(data.streak_days), note: "with counted time" },
  ];

  return (
    <div className="grid min-w-0 gap-3">
      <PageHead
        title="Today"
        line={longDate(data.today.date)}
        actions={data.devices.length > 0 && (
          <span className="page-head-status" data-on={online > 0 || undefined}>
            <i aria-hidden="true" />
            {online > 0 ? `${online} ${online === 1 ? "computer" : "computers"} online` : "No computer online"}
          </span>
        )}
      />

      {status.state === "ready" && status.data.findings.length > 0 && (
        <p role="status">Some time may not be counted. <a className="ui-link" href="/app/computers/" onClick={navigateWithinApp}>See what to do</a></p>
      )}

      <section className="hero-card" aria-label="Counted today">
        <div className="hero-main">
          <p className="hero-label">Counted today</p>
          <p className="hero-total">{duration(counted)}</p>
          {available ? (
            <>
              <SplitWithKey label="Counted time by activity" parts={splitParts(split).map((p) => ({ ...p, note: PART_NOTES[p.id] }))} />
              {Math.abs(counted - breakdown.seconds) > 1 && (
                <p className="ui-caption">
                  {counted > breakdown.seconds ? `The split covers ${duration(breakdown.seconds)} of the counted total.` : "The timed split and the daily total don’t match in this report."}
                </p>
              )}
            </>
          ) : hasCountedTime ? (
            <p className="ui-caption">{breakdown.overlaps ? "A reliable split isn’t available for this report." : "The total is available, but timed categories aren’t reported."}</p>
          ) : (
            <p className="hero-note !mt-0">
              Your first counted minutes show up here. <a className="ui-link" href="/docs/install/">Get started with Parallax</a>
            </p>
          )}
        </div>
        <Facts items={facts} />
      </section>

      <Widget title="Your day" actions={<a className="ui-link" href={replayHref(data.today.date)} onClick={navigateWithinApp}>Open the day</a>}>
        <DayStrip spans={data.today_spans} detail={detail} />
        <ExactTimeline data={data} />
      </Widget>

      <GoalsWidget at={data.generated_at} />

      <div className="two-up">
        <Projects data={data} />
        <Widget title="What it was" hint="Today">
          {available ? (
            <SeriesList
              share
              empty=""
              rows={[...breakdown.rows].sort((a, b) => b.seconds - a.seconds).map((r) => ({
                key: r.id,
                label: <span title={r.description}>{r.label}</span>,
                note: ESTIMATED.has(r.id) ? "estimate" : undefined,
                value: r.seconds,
              }))}
            />
          ) : (
            <EmptyState title="No categories yet" />
          )}
          <WindowLabels days={windows} />
        </Widget>
      </div>

      <p className="ui-caption">
        Counted work time includes editor, terminal and testing activity, and separately labelled estimates for writing prompts, reading replies and short work pauses. Agent runtime and unsupported gaps are not added.{" "}
        <a className="ui-link" href="/docs/limitations/">Limitations</a>
      </p>
    </div>
  );
}

/** The three lanes to the second, with the tracking evidence. Built only once it is opened. */
function ExactTimeline({ data }: { data: Dashboard }) {
  const [open, setOpen] = useState(false);
  return (
    <details className="disclosure" onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>Exact timeline and evidence</summary>
      {open && (
        <div>
          <ActivityTimeline spans={data.today_spans} detail={data.today_detail} agentTotal={data.today.agent_s} countedTotal={data.today.counted_s} />
        </div>
      )}
    </details>
  );
}

function Projects({ data }: { data: Dashboard }) {
  const projects = data.today_detail?.projects;
  // Today's split per project comes from the hourly history; it is drawn only where it adds up to the project's total.
  const splits = useMemo(() => projectSplits(data.history ?? [], new Set([data.today.date])), [data.history, data.today.date]);
  const rows = (projects ?? []).filter((p) => p.seconds > 0).map((p) => {
    const split = splits.get(p.name);
    return {
      key: p.name,
      seconds: p.seconds,
      split: split && accountsFor(split, p.seconds) ? split : undefined,
      name: (
        <>
          {p.name && p.linkable !== false ? (
            <a href={projectHref(p.name)} className="hover:underline" title={p.name}>{p.name}</a>
          ) : (
            <span className="text-dim" title={p.name || undefined}>{p.name || "Unassigned"}</span>
          )}
          {p.repo_url && (
            <a href={p.repo_url} className="project-repo" target="_blank" rel="noopener noreferrer" aria-label={`Open ${p.repo_suggested === false ? "repository" : "suggested repository"} for ${p.name} in a new tab`} title={p.repo_suggested === false ? "Repository" : "Suggested repository"}><Icon name="external" /></a>
          )}
        </>
      ),
    };
  });
  return (
    <Widget title="Projects" hint="Today">
      {projects === undefined ? (
        <EmptyState title="Project breakdown unavailable" text="This server version does not report today's project details." />
      ) : rows.length === 0 ? (
        <EmptyState title="No projects counted today" />
      ) : (
        <>
          {rows.some((r) => r.split) && <GroupKey rows={rows} />}
          <SplitRows rows={rows} label="Projects by counted time today" />
        </>
      )}
    </Widget>
  );
}

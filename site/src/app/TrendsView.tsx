import { useState } from "react";
import { Area, AreaChart } from "@/components/charts/area-chart";
import { Grid } from "@/components/charts/grid";
import { ChartTooltip } from "@/components/charts/tooltip";
import { Tip } from "../components/graphs/Tip";
import { CATEGORY, addTogether, dailyTotalsInRange, fromIso, perDay, total, totalsBy, weekStart } from "./analytics";
import type { ViewProps } from "./AnalyticsFrame";
import { CLASSES, COLOURS, duration, shortDate } from "./format";
import { BarList } from "./parts";
import { TimeByDay } from "./StackedDays";
import { WeeksByProject } from "./WeeksByProject";
import type { ClassId, DayTotal, Entry } from "./types";
import { EmptyState } from "./ui/EmptyState";
import { SegmentedControl } from "./ui/SegmentedControl";
import { StatTile } from "./ui/StatTile";
import { Widget } from "./ui/Widget";
import SourcesComparison from "./SourcesComparison";

export default function TrendsView({ data, entries, dates, rangeLabel }: ViewProps) {
  const comparison = <SourcesComparison daily={data.days} dates={dates} />;
  if (entries === undefined) {
    const recentDays = dailyTotalsInRange(data.days, dates);
    const coverage = recentDays.length < dates.length
      ? `Only the most recent 30 days of daily totals are available; ${recentDays.length} of ${dates.length} selected dates are shown.`
      : `Daily totals for ${rangeLabel.toLowerCase()}.`;
    return (
      <div className="grid min-w-0 gap-3">
        <Widget title="Day by day" meta={`${coverage} Project and language filters need detailed activity.`}>
          {recentDays.length ? <TimeByDay days={recentDays} /> : <EmptyState title="No daily totals in this range" text="Choose dates within the most recent 30 days to see this chart." />}
        </Widget>
        <Widget title="Weeks by project" meta="Weekly totals use the recent daily summaries. The project split needs a detailed activity timeline.">
          {recentDays.length ? (
            <>
              <TimeByDay days={byWeek(recentDays)} weekly />
              <p className="ui-caption mt-3">Counted time and agent runtime are grouped by week. The project breakdown will appear when activity can be matched to each day and project.</p>
            </>
          ) : (
            <EmptyState title="No weekly totals in this range" text="Choose dates within the most recent 30 days to see the available weekly totals." />
          )}
        </Widget>
        {comparison}
      </div>
    );
  }
  return (
    <div className="grid min-w-0 gap-3">
      <History entries={entries} dates={dates} order={totalsBy(data.history ?? [], "project").map((t) => t.name)} />
      {comparison}
    </div>
  );
}

/** One row per week. Each row takes the date of the week's first day in the range. */
function byWeek(days: DayTotal[]): DayTotal[] {
  const out: DayTotal[] = [];
  let current: DayTotal | undefined;
  let week = "";
  for (const d of days) {
    const monday = weekStart(d.date);
    if (!current || monday !== week) {
      week = monday;
      current = { date: d.date, counted_s: 0, agent_s: 0, together_s: 0 };
      out.push(current);
    }
    current.counted_s += d.counted_s;
    current.agent_s += d.agent_s;
    current.together_s = addTogether(current.together_s, d.together_s);
  }
  return out;
}

function History({ entries, dates, order }: { entries: Entry[]; dates: string[]; order: string[] }) {
  const [picked, setPicked] = useState<"day" | "week" | null>(null);
  const sum = total(entries);
  if (sum.counted_s === 0 && sum.agent_s === 0) {
    return <EmptyState title="Nothing in this range" text="No time matches this range and these filters." />;
  }

  const days = perDay(entries, dates);
  // Past about three months, daily bars are too thin to point at. Under two weeks, weeks say too little.
  const choice = dates.length > 14 && dates.length <= 92;
  const weekly = choice && picked !== null ? picked === "week" : dates.length > 62;
  const rows = weekly ? byWeek(days) : days;
  const countedDays = days.filter((d) => d.counted_s > 0).length;
  const best = days.reduce<DayTotal | undefined>((top, d) => (!top || d.counted_s > top.counted_s ? d : top), undefined);
  const hasBest = best !== undefined && best.counted_s > 0;
  const average = sum.counted_s / Math.max(dates.length, 1);

  // Running totals, in minutes so the tooltip matches the rest of the page.
  let counted = 0;
  let agent = 0;
  const running = days.map((d) => {
    counted += d.counted_s;
    agent += d.agent_s;
    return { date: fromIso(d.date), label: shortDate(d.date), counted: Math.round(counted / 60), agent: Math.round(agent / 60) };
  });
  const runningHasData = running.some((r) => r.counted > 0 || r.agent > 0);

  const kinds = totalsBy(entries, "kind")
    .filter((t) => t.counted_s > 0)
    .map((t) => ({
      key: t.name,
      label: CLASSES[t.name as ClassId].label,
      seconds: t.counted_s,
      note: CLASSES[t.name as ClassId].note,
      color: CATEGORY[Object.keys(CLASSES).indexOf(t.name)], // the same colour as in the kinds donut
    }));

  return (
    <div className="grid min-w-0 gap-3">
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-5">
        <StatTile label="Counted" value={duration(sum.counted_s)} colour={COLOURS.counted} />
        <StatTile label="Agent ran" value={duration(sum.agent_s)} colour={COLOURS.agent} note="Not added to counted time." />
        <StatTile
          label="Average counted per day"
          value={duration(average)}
          note={`Counted time divided by the ${dates.length} dates in this range.`}
        />
        <StatTile label="Days with counted time" value={`${countedDays} of ${dates.length}`} />
        <StatTile
          label="Best day"
          value={hasBest ? shortDate(best.date) : "None"}
          note={hasBest ? `${duration(best.counted_s)} counted` : "No counted time in this range."}
        />
      </div>

      <Widget
        title={weekly ? "Week by week" : "Day by day"}
        meta={weekly ? "Each week starts on a Monday. The first and last can be part weeks." : undefined}
        actions={
          choice ? (
            <SegmentedControl
              label="Bar length"
              value={weekly ? "week" : "day"}
              options={[["day", "Days"], ["week", "Weeks"]] as const}
              onChange={setPicked}
            />
          ) : undefined
        }
      >
        {/* The key resets the legend choice when the bars change meaning. */}
        <TimeByDay key={weekly ? "week" : "day"} days={rows} weekly={weekly} />
      </Widget>

      <Widget title="Weeks by project" meta="Counted time only, in hours. Weeks start on a Monday. The five projects with the most counted time keep a colour; the rest are put together as Other.">
        <WeeksByProject entries={entries} dates={dates} order={order} />
      </Widget>

      <Widget title="Running total" meta="Counted time and agent runtime added up across the range, as two separate lines.">
        {dates.length < 2 ? (
          <EmptyState title="One day only" text="Choose a range of more than one day to see a running total." />
        ) : !runningHasData ? (
          <EmptyState title="Not enough time" text="There is not enough time in this range to draw a line." />
        ) : (
          <RunningChart data={running} />
        )}
      </Widget>

      <Widget title="How your time was counted" meta="Each kind of counted time, largest first.">
        <BarList rows={kinds} empty="No counted time in this range." />
      </Widget>
    </div>
  );
}

function RunningChart({ data }: { data: { label: string; counted: number; agent: number }[] }) {
  const first = data[0]?.label ?? "";
  const last = data[data.length - 1]?.label ?? "";
  const end = data[data.length - 1];
  return (
    <div className="grid gap-3">
      <div className="flex flex-wrap gap-x-5 gap-y-1 text-[13px] text-dim">
        <span className="flex items-center gap-2"><i className="size-2.5 rounded-sm bg-counted" />Counted</span>
        <span className="flex items-center gap-2"><i className="size-2.5 rounded-sm bg-agent" />Agent running (not added)</span>
      </div>
      <div
        className="h-[240px]"
        role="img"
        aria-label={`Running total from ${first} to ${last}. By the end: counted ${duration((end?.counted ?? 0) * 60)}, agent running ${duration((end?.agent ?? 0) * 60)}.`}
      >
        <AreaChart data={data} aspectRatio="auto" className="h-full" margin={{ top: 8, right: 0, bottom: 8, left: 0 }}>
          <Grid horizontal numTicksRows={4} />
          {/* fillOpacity 0 draws lines only, so there is no gradient fill. */}
          <Area dataKey="counted" fill={COLOURS.counted} stroke={COLOURS.counted} fillOpacity={0} strokeWidth={2} />
          <Area dataKey="agent" fill={COLOURS.agent} stroke={COLOURS.agent} fillOpacity={0} strokeWidth={2} />
          <ChartTooltip
            showDatePill={false}
            showDots={false}
            content={({ point }) => (
              <Tip
                title={point.label as string}
                rows={[
                  { name: "Counted", colour: COLOURS.counted, minutes: point.counted as number },
                  { name: "Agent running", colour: COLOURS.agent, minutes: point.agent as number },
                ]}
              />
            )}
          />
        </AreaChart>
      </div>
      <div className="flex justify-between text-[12px] text-subtle">
        <span>{first}</span>
        <span>{last}</span>
      </div>
    </div>
  );
}

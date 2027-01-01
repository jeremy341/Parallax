import { useState } from "react";
import { Area, AreaChart } from "@/components/charts/area-chart";
import { ChartTooltip } from "@/components/charts/tooltip";
import { Tip } from "../components/graphs/Tip";
import { applyFilters, countedKindRows, dailyTotalsInRange, fromIso, perDay, total, totalsBy } from "./analytics";
import type { ViewProps } from "./AnalyticsFrame";
import { COLOURS, duration, shortDate } from "./format";
import { changes, historyStart, minuteChange, periodsOf } from "./compare";
import { PeriodChange } from "./PeriodChange";
import { minuteTicks, minutesText, ValueTicks } from "./stack";
import { projectSplits, splitOf, splitParts, emptySplit, GROUPS } from "./split";
import { Facts, GroupKey, SeriesList, SplitRows, SplitWithKey } from "./ui/calm";
import { columnsOf, DayColumns } from "./ui/DayColumns";
import { WeeksByProject } from "./WeeksByProject";
import type { DayTotal, Entry } from "./types";
import { EmptyState } from "./ui/EmptyState";
import { SegmentedControl } from "./ui/SegmentedControl";
import { Widget } from "./ui/Widget";
import SourcesComparison from "./SourcesComparison";

export default function TrendsView({ data, entries, dates, rangeLabel, filters }: ViewProps) {
  const comparison = <SourcesComparison daily={data.days} dates={dates} />;
  if (entries === undefined) {
    const recentDays = dailyTotalsInRange(data.days, dates);
    const coverage = recentDays.length < dates.length
      ? `Only the most recent 30 days of daily totals are available; ${recentDays.length} of ${dates.length} selected dates are shown.`
      : `Daily totals for ${rangeLabel.toLowerCase()}.`;
    return (
      <div className="grid min-w-0 gap-3">
        <Widget title="Day by day" meta={`${coverage} Project and language filters need detailed activity.`}>
          {recentDays.length ? <DayColumns columns={columnsOf(recentDays)} label="Time by day" /> : <EmptyState title="No daily totals in this range" text="Choose dates within the most recent 30 days to see this chart." />}
        </Widget>
        <Widget title="Week by week" meta="Weekly totals use the recent daily summaries. The split needs a detailed activity timeline.">
          {recentDays.length ? (
            <DayColumns weekly columns={columnsOf(recentDays, undefined, true)} label="Time by week" />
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
      <History entries={entries} dates={dates} order={totalsBy(data.history ?? [], "project").map((t) => t.name)} before={periodBefore(data, dates, filters)} today={data.today.date} />
      {comparison}
    </div>
  );
}

/** The line under the total. It only compares the whole range; the card below says so when it falls back to a week. */
function verdictOf({ periods, now, before }: ReturnType<typeof periodBefore>, length: number, partial: boolean) {
  if (!periods || periods.lastWeek) return undefined;
  const change = minuteChange(now, before);
  const what = length === 1 ? "the day before" : `the ${length} days before`;
  return change === 0 ? `About the same as ${what}.` : `${duration(Math.abs(change))} ${change > 0 ? "more" : "less"} than ${what}${partial ? ", with today still going" : ""}.`;
}

/** The range and the one before it, with the same filters. */
function periodBefore(data: ViewProps["data"], dates: string[], filters: ViewProps["filters"]) {
  const history = data.history ?? [];
  const since = historyStart(history);
  const periods = periodsOf(dates, since);
  const found = periods ? changes(applyFilters(history, filters, [...periods.previous, ...periods.current]), periods, 6) : undefined;
  return { since, periods, rows: found?.rows ?? [], more: found?.more ?? 0, now: found?.now ?? 0, before: found?.before ?? 0 };
}

function History({ entries, dates, order, before, today }: { entries: Entry[]; dates: string[]; order: string[]; before: ReturnType<typeof periodBefore>; today: string }) {
  const [picked, setPicked] = useState<"day" | "week" | null>(null);
  const sum = total(entries);
  if (sum.counted_s === 0 && sum.agent_s === 0) {
    return (
      <>
        <EmptyState title="Nothing in this range" text="No time matches this range and these filters." />
        {before.before > 0 && <PeriodChange {...before} today={today} />}
      </>
    );
  }
  const verdict = before.periods && verdictOf(before, dates.length, dates.at(-1) === today);

  const days = perDay(entries, dates);
  // Past about three months, daily bars are too thin to point at. Under two weeks, weeks say too little.
  const choice = dates.length > 14 && dates.length <= 92;
  const weekly = choice && picked !== null ? picked === "week" : dates.length > 62;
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

  const kinds = countedKindRows(entries).map((k) => ({ key: k.key, label: k.label, value: k.seconds }));
  const split = splitOf(entries.map((e) => ({ kind: e.kind, seconds: e.counted_s })));
  const splits = projectSplits(entries);
  const ranked = totalsBy(entries, "project").filter((t) => t.counted_s > 0);
  const rest = emptySplit();
  for (const t of ranked.slice(6)) for (const g of GROUPS) rest[g.id] += splits.get(t.name)?.[g.id] ?? 0;
  const projectRows = ranked.slice(0, 6).map((t) => ({ key: t.name, name: <span title={t.name}>{t.name || "No project"}</span>, seconds: t.counted_s, split: splits.get(t.name) }));
  if (ranked.length > 6) projectRows.push({ key: "\u0000other", name: <span className="text-dim">{ranked.length - 6} more</span>, seconds: ranked.slice(6).reduce((sum, t) => sum + t.counted_s, 0), split: rest });

  return (
    <div className="grid min-w-0 gap-3">
      <section className="hero-card" aria-label="This range">
        <div className="hero-main">
          <p className="hero-label">Counted in this range</p>
          <p className="hero-total">{duration(sum.counted_s)}</p>
          {verdict && <p className="hero-note !mt-0 !mb-3">{verdict}</p>}
          <SplitWithKey label="Counted time by activity" parts={splitParts(split)} />
        </div>
        <Facts items={[
          { label: "Agent runtime", value: duration(sum.agent_s), note: "not added", striped: true },
          { label: "Average per day", value: duration(average), note: `over ${dates.length} ${dates.length === 1 ? "date" : "dates"}` },
          { label: "Days with counted time", value: `${countedDays} of ${dates.length}` },
          { label: "Best day", value: hasBest ? shortDate(best.date) : "None", note: hasBest ? `${duration(best.counted_s)} counted` : undefined },
        ]} />
      </section>

      <Widget
        title={weekly ? "Week by week" : "Day by day"}
        meta={weekly ? "Each week starts on a Monday. The first and last can be part weeks." : undefined}
        actions={
          choice ? (
            <SegmentedControl
              label="Column length"
              value={weekly ? "week" : "day"}
              options={[["day", "Days"], ["week", "Weeks"]] as const}
              onChange={setPicked}
            />
          ) : undefined
        }
      >
        <DayColumns key={weekly ? "week" : "day"} weekly={weekly} columns={columnsOf(days, entries, weekly)} label={weekly ? "Time by week" : "Time by day"} />
      </Widget>

      <div className="two-up">
        <Widget title="Projects">
          <GroupKey rows={projectRows} />
          <SplitRows rows={projectRows} label="Projects by counted time in this range" />
        </Widget>
        <Widget title="What it was">
          <SeriesList share rows={kinds} empty="No counted time in this range." />
        </Widget>
      </div>

      <PeriodChange {...before} today={today} />

      <Widget title="Weeks by project" meta="Counted time only, in hours. Weeks start on a Monday. The five projects with the most counted time keep a colour; the rest are put together as Other.">
        <WeeksByProject entries={entries} dates={dates} order={order} />
      </Widget>

      <Widget title="Running total">
        <details className="disclosure">
          <summary>Counted time and agent runtime added up across the range, as two lines</summary>
          <div>
            {dates.length < 2 ? (
              <EmptyState title="One day only" text="Choose a range of more than one day to see a running total." />
            ) : !runningHasData ? (
              <EmptyState title="Not enough time" text="There is not enough time in this range to draw a line." />
            ) : (
              <RunningChart data={running} />
            )}
          </div>
        </details>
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
        <AreaChart data={data} aspectRatio="auto" className="h-full" margin={{ top: 8, right: 0, bottom: 8, left: 44 }}>
          <ValueTicks format={minutesText} values={minuteTicks(Math.max(end?.counted ?? 0, end?.agent ?? 0))} />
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
      <div className="flex justify-between pl-11 text-[12px] text-subtle">
        <span>{first}</span>
        <span>{last}</span>
      </div>
    </div>
  );
}

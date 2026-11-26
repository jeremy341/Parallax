// Habits: when and how often counted time happened. Streaks, averages, a 12-month calendar, and the weekday and hour rhythm.
import { Bar } from "@/components/charts/bar";
import { BarChart } from "@/components/charts/bar-chart";
import { BarXAxis } from "@/components/charts/bar-x-axis";
import { Grid } from "@/components/charts/grid";
import { ChartTooltip } from "@/components/charts/tooltip";
import { Tip } from "../components/graphs/Tip";
import { ActivityCalendar } from "./ActivityCalendar";
import { fromIso } from "./analytics";
import type { ViewProps } from "./AnalyticsFrame";
import { COLOURS, duration } from "./format";
import { EmptyState } from "./ui/EmptyState";
import { StatTile } from "./ui/StatTile";
import { WeekHourGrid } from "./WeekHourGrid";
import { Widget } from "./ui/Widget";

const DAY_LONG = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const DAY_SHORT = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
/** Weekday numbers as Date.getDay() gives them (Sunday = 0), Monday first. */
const MON_FIRST = [1, 2, 3, 4, 5, 6, 0];

const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;
const pad = (h: number) => String(h).padStart(2, "0");

export default function HabitsView({ data, entries, dates, lastYear }: ViewProps) {
  const currentStreak = (
    <StatTile label="Current streak" value={plural(data.streak_days, "day")} note="Not affected by the range or filters" />
  );

  if (!entries) {
    return (
      <div className="grid gap-3">
        <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">{currentStreak}</div>
        <Widget title="Activity calendar and rhythm">
          <EmptyState title="Not reported" text="These charts need history, and the server doesn't send it yet." />
        </Widget>
      </div>
    );
  }

  // Counted seconds per day, in this range with these filters.
  const perDay = new Map<string, number>();
  for (const e of entries) perDay.set(e.date, (perDay.get(e.date) ?? 0) + e.counted_s);
  const rangeTotal = [...perDay.values()].reduce((sum, s) => sum + s, 0);
  const workedDays = [...perDay.values()].filter((s) => s > 0).length;

  let longest = 0;
  let run = 0;
  for (const d of dates) {
    if ((perDay.get(d) ?? 0) > 0) {
      run++;
      longest = Math.max(longest, run);
    } else {
      run = 0;
    }
  }

  // Average per weekday: the weekday's total divided by how many times that weekday occurs in the range.
  const weekSeconds = Array.from({ length: 7 }, () => 0);
  const weekOccurs = Array.from({ length: 7 }, () => 0);
  for (const d of dates) weekOccurs[fromIso(d).getDay()]++;
  for (const e of entries) weekSeconds[fromIso(e.date).getDay()] += e.counted_s;
  const weekAvg = weekSeconds.map((s, w) => (weekOccurs[w] ? s / weekOccurs[w] : 0));
  let busiestWeekday = -1;
  for (const w of MON_FIRST) {
    if (weekAvg[w] > 0 && (busiestWeekday < 0 || weekAvg[w] > weekAvg[busiestWeekday])) busiestWeekday = w;
  }

  const hourSeconds = Array.from({ length: 24 }, () => 0);
  for (const e of entries) hourSeconds[e.hour] += e.counted_s;
  const busiestHour = hourSeconds.indexOf(Math.max(...hourSeconds));

  const figures = (
    <div className="grid grid-cols-2 gap-3 xl:grid-cols-4">
      {currentStreak}
      <StatTile label="Longest streak in this range" value={plural(longest, "day")} note="Days in a row with counted time" />
      <StatTile
        label="Average on days you worked"
        value={workedDays ? duration(rangeTotal / workedDays) : "None"}
        note={workedDays ? `${plural(workedDays, "day")} with counted time` : "No days with counted time"}
      />
      <StatTile
        label="Busiest weekday"
        value={busiestWeekday >= 0 ? DAY_LONG[busiestWeekday] : "None"}
        note={busiestWeekday >= 0 ? `${duration(weekAvg[busiestWeekday])} on average` : "No counted time"}
      />
    </div>
  );

  if (rangeTotal === 0) {
    return (
      <div className="grid gap-3">
        {figures}
        <EmptyState title="No counted time" text="Nothing in this range with these filters." />
      </div>
    );
  }

  const weekdayData = MON_FIRST.map((w) => ({ day: DAY_SHORT[w], name: DAY_LONG[w], minutes: weekAvg[w] / 60 }));
  const hourData = hourSeconds.map((s, h) => ({ hour: pad(h), label: `${pad(h)}:00`, minutes: s / 60 }));

  return (
    <div className="grid min-w-0 gap-3">
      {figures}

      <Widget title="Activity calendar" meta="Counted time with your filters. The date range does not change it.">
        <ActivityCalendar history={lastYear ?? []} today={data.today.date} />
      </Widget>

      <Widget title="When you work" meta="Total counted time for each weekday and hour, in this range and with these filters.">
        <WeekHourGrid entries={entries} />
      </Widget>

      <div className="grid min-w-0 gap-3 lg:grid-cols-2">
        <Widget
          title="By weekday"
          meta="Average counted time for each weekday, Monday first. Each weekday's total is divided by how many times that weekday occurs in this range."
        >
          <div
            className="h-[240px]"
            role="img"
            aria-label={`Average counted time by weekday. Busiest: ${DAY_LONG[busiestWeekday]}, ${duration(weekAvg[busiestWeekday])} on average.`}
          >
            <BarChart data={weekdayData} xDataKey="day" aspectRatio="auto" className="h-full" barGap={0.25} margin={{ top: 8, right: 0, bottom: 28, left: 0 }}>
              <Grid horizontal numTicksRows={4} />
              <Bar dataKey="minutes" fill={COLOURS.counted} lineCap={4} />
              <BarXAxis maxLabels={7} />
              <ChartTooltip
                showDatePill={false}
                showDots={false}
                content={({ point }) => (
                  <Tip
                    title={point.name as string}
                    rows={[{ name: "Average", colour: COLOURS.counted, minutes: Math.round(point.minutes as number) }]}
                  />
                )}
              />
            </BarChart>
          </div>
        </Widget>

        <Widget title="By hour of day" meta="Total counted time for each hour, in your timezone.">
          <div
            className="h-[240px]"
            role="img"
            aria-label={`Counted time by hour of day. Busiest: ${pad(busiestHour)}:00, ${duration(hourSeconds[busiestHour])} in total.`}
          >
            <BarChart data={hourData} xDataKey="hour" aspectRatio="auto" className="h-full" barGap={0.25} margin={{ top: 8, right: 0, bottom: 28, left: 0 }}>
              <Grid horizontal numTicksRows={4} />
              <Bar dataKey="minutes" fill={COLOURS.counted} lineCap={2} />
              <BarXAxis maxLabels={6} />
              <ChartTooltip
                showDatePill={false}
                showDots={false}
                content={({ point }) => (
                  <Tip
                    title={point.label as string}
                    rows={[{ name: "Counted", colour: COLOURS.counted, minutes: Math.round(point.minutes as number) }]}
                  />
                )}
              />
            </BarChart>
          </div>
        </Widget>
      </div>
    </div>
  );
}

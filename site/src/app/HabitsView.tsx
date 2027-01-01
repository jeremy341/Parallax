// Habits: when and how often counted time happened. Streaks, averages, a 12-month calendar, and the weekday and hour rhythm.
import { Bar } from "@/components/charts/bar";
import { BarChart } from "@/components/charts/bar-chart";
import { BarXAxis } from "@/components/charts/bar-x-axis";
import { ChartTooltip } from "@/components/charts/tooltip";
import { Tip } from "../components/graphs/Tip";
import { ActivityCalendar } from "./ActivityCalendar";
import { dailyTotalsInRange, fromIso } from "./analytics";
import type { ViewProps } from "./AnalyticsFrame";
import { COLOURS, duration, shortDate } from "./format";
import { minuteTicks, minutesText, ValueTicks } from "./stack";
import { EmptyState } from "./ui/EmptyState";
import { Facts } from "./ui/calm";
import { FocusStretches, LevelsAndMilestones } from "./FocusAndLevels";
import { WeekHourGrid } from "./WeekHourGrid";
import { Widget } from "./ui/Widget";
import type { DayTotal } from "./types";

const DAY_LONG = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const DAY_SHORT = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
/** Weekday numbers as Date.getDay() gives them (Sunday = 0), Monday first. */
const MON_FIRST = [1, 2, 3, 4, 5, 6, 0];

const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;
const pad = (h: number) => String(h).padStart(2, "0");

export default function HabitsView(props: ViewProps) {
  const { dates } = props;
  return (
    <div className="grid min-w-0 gap-3">
      <Habits {...props} />
      {dates.length > 0 && <FocusStretches from={dates[0]} to={dates[dates.length - 1]} />}
      <LevelsAndMilestones />
    </div>
  );
}

function Habits({ data, entries, dates, lastYear }: ViewProps) {
  if (!entries) {
    return <RecentHabits data={data} dates={dates} />;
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
    <Widget title="Your habits" className="facts-row">
      <Facts
        items={[
          { label: "Current streak", value: plural(data.streak_days, "day"), note: "Not affected by the range or filters" },
          { label: "Longest in this range", value: plural(longest, "day"), note: "Days in a row with counted time" },
          {
            label: "Average day you worked",
            value: workedDays ? duration(rangeTotal / workedDays) : "None",
            note: workedDays ? `${plural(workedDays, "day")} with counted time` : "No days with counted time",
          },
          {
            label: "Busiest weekday",
            value: busiestWeekday >= 0 ? DAY_LONG[busiestWeekday] : "None",
            note: busiestWeekday >= 0 ? `${duration(weekAvg[busiestWeekday])} on average` : "No counted time",
          },
        ]}
      />
    </Widget>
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
            <BarChart data={weekdayData} xDataKey="day" aspectRatio="auto" className="h-full" barGap={0.25} margin={{ top: 8, right: 0, bottom: 28, left: 44 }}>
              <ValueTicks format={minutesText} values={minuteTicks(Math.max(...weekdayData.map((d) => d.minutes)))} />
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
            <BarChart data={hourData} xDataKey="hour" aspectRatio="auto" className="h-full" barGap={0.25} margin={{ top: 8, right: 0, bottom: 28, left: 44 }}>
              <ValueTicks format={minutesText} values={minuteTicks(Math.max(...hourData.map((d) => d.minutes)))} />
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

function RecentHabits({ data, dates }: Pick<ViewProps, "data" | "dates">) {
  const days = dailyTotalsInRange(data.days, dates);
  const active = days.filter((day) => day.counted_s > 0);
  const total = days.reduce((sum, day) => sum + day.counted_s, 0);
  const average = active.length ? total / active.length : 0;
  const best = active.reduce<DayTotal | undefined>((top, day) => !top || day.counted_s > top.counted_s ? day : top, undefined);
  let longest = 0;
  let run = 0;
  for (const day of days) {
    run = day.counted_s > 0 ? run + 1 : 0;
    longest = Math.max(longest, run);
  }

  const weekdaySeconds = Array.from({ length: 7 }, () => 0);
  const weekdayDays = Array.from({ length: 7 }, () => 0);
  for (const day of days) {
    const weekday = fromIso(day.date).getDay();
    weekdaySeconds[weekday] += day.counted_s;
    weekdayDays[weekday]++;
  }
  const weekdayAverage = weekdaySeconds.map((seconds, weekday) => weekdayDays[weekday] ? seconds / weekdayDays[weekday] : 0);
  const busiestWeekday = MON_FIRST.reduce<number | undefined>((bestDay, weekday) => {
    if (weekdayAverage[weekday] <= 0) return bestDay;
    return bestDay === undefined || weekdayAverage[weekday] > weekdayAverage[bestDay] ? weekday : bestDay;
  }, undefined);
  const coverage = days.length < dates.length
    ? `Daily totals cover ${days.length} of ${dates.length} selected dates. Only the most recent 30 days are available.`
    : `Daily totals for ${days.length} ${days.length === 1 ? "day" : "days"} in the selected range.`;
  const weekdayData = MON_FIRST.map((weekday) => ({
    day: DAY_SHORT[weekday],
    name: DAY_LONG[weekday],
    minutes: weekdayAverage[weekday] / 60,
    seconds: weekdayAverage[weekday],
  }));

  return (
    <div className="grid min-w-0 gap-3">
      <Widget title="Your habits" className="facts-row">
        <Facts
          items={[
            { label: "Current streak", value: plural(data.streak_days, "day"), note: "Not affected by the date range or filters" },
            { label: "Longest in these days", value: plural(longest, "day"), note: "Based on the daily totals" },
            { label: "Average day you worked", value: active.length ? duration(average) : "None", note: active.length ? `${plural(active.length, "day")} with counted time, all projects` : "No counted days in this range" },
            { label: "Best day", value: best ? shortDate(best.date) : "None", note: best ? `${duration(best.counted_s)} counted, all projects` : "No counted time in this range" },
          ]}
        />
      </Widget>

      <Widget title="Activity calendar" meta="One square per day, for the most recent 30 days. Focus or tap a square for its total.">
        <ActivityCalendar dailyTotals={data.days} today={data.today.date} />
      </Widget>

      <Widget title="When you work" meta="Hourly patterns use the time of each counted activity span.">
        <WeekHourGrid entries={undefined} />
      </Widget>

      <Widget title="By weekday" meta={`Average counted time, Monday first, across all projects. ${coverage}`}>
        {active.length === 0 ? (
          <EmptyState title="No counted time in these days" text="Weekday averages will appear when the recent daily totals include counted time." />
        ) : (
          <>
            <p className="mb-2 flex items-center gap-2 ui-caption"><i className="size-2.5 rounded-sm bg-counted" aria-hidden="true" />Average counted time</p>
            <div
              className="h-[240px]"
              role="img"
              aria-label={`Average counted time by weekday. ${busiestWeekday === undefined ? "No counted time in these days." : `Busiest: ${DAY_LONG[busiestWeekday]}, ${duration(weekdayAverage[busiestWeekday])} on average.`}`}
            >
              <BarChart data={weekdayData} xDataKey="day" aspectRatio="auto" className="h-full" barGap={0.25} margin={{ top: 8, right: 0, bottom: 28, left: 44 }}>
                <ValueTicks format={minutesText} values={minuteTicks(Math.max(...weekdayData.map((d) => d.minutes)))} />
                <Bar dataKey="minutes" fill={COLOURS.counted} lineCap={4} />
                <BarXAxis maxLabels={7} />
                <ChartTooltip
                  showDatePill={false}
                  showDots={false}
                  content={({ point }) => (
                    <Tip title={point.name as string} rows={[{ name: "Average", colour: COLOURS.counted, minutes: Math.round(point.minutes as number) }]} />
                  )}
                />
              </BarChart>
            </div>
            <div className="sr-only">
              <table>
                <caption>Average counted time by weekday</caption>
                <thead><tr><th scope="col">Weekday</th><th scope="col">Average counted time</th></tr></thead>
                <tbody>{weekdayData.map((day) => <tr key={day.name}><th scope="row">{day.name}</th><td>{duration(day.seconds)}</td></tr>)}</tbody>
              </table>
            </div>
          </>
        )}
      </Widget>

      <Widget title="By hour of day" meta="This view needs the time of day for each counted activity span.">
        <EmptyState title="Hourly totals need more detail" text="A daily total does not include the hour when work happened. This chart will fill in when a detailed activity timeline is available." />
      </Widget>
    </div>
  );
}

// The activity calendar: Bklit's heatmap, with the chart and its legend sharing one hover state.
// We cut the data to the user's today ourselves and turn Bklit's ghost cells off, because Bklit decides those
// from the browser's clock, which can be on another day than the user's timezone.
import { useRef, useState } from "react";
import { useElementSize } from "@/components/charts/chart-parent-size";
import {
  getHeatmapColumnMonthAnchor,
  HeatmapCells,
  HeatmapChart,
  type HeatmapColumn,
  HeatmapInteractionBoundary,
  HeatmapInteractionProvider,
  HeatmapLegend,
  HeatmapXAxis,
  HeatmapYAxis,
  useHeatmapInteraction,
} from "@/components/charts/heatmap";
import { fromIso, iso } from "./analytics";
import { duration, shortDate } from "./format";
import type { DayTotal, Entry } from "./types";

const MARGIN = { top: 22, right: 20, bottom: 0, left: 36 }; // the right side leaves room for a late month label
const GAP = 3;
const MIN_PITCH = 14; // cell plus gap, in pixels: narrower screens show fewer weeks, not smaller squares
const TIP_WIDTH = 184;

const addDays = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);

/**
 * Level 0 to 4 for each day. Days with counted time are ranked against each other, so the busiest day always
 * gets the strongest shade, even when it is the only one, and equal days always look the same.
 */
export function levels(minutesByDay: Map<string, number>): (minutes: number) => number {
  const sorted = [...minutesByDay.values()].filter((m) => m > 0).sort((a, b) => a - b);
  return (minutes) => (minutes <= 0 || !sorted.length ? 0 : Math.ceil((4 * sorted.filter((m) => m <= minutes).length) / sorted.length));
}

/**
 * Sunday-first week columns over the `windowDays` ending today. Each square's count is its level, which is what the
 * heatmap colours by. The first column starts on a Sunday inside the window; the last one stops at today.
 */
export function weeks(minutesByDay: Map<string, number>, today: string, windowDays = 365): HeatmapColumn[] {
  const level = levels(minutesByDay);
  const end = fromIso(today);
  let start = addDays(end, -(windowDays - 1));
  start = addDays(start, (7 - start.getDay()) % 7);
  const columns: HeatmapColumn[] = [];
  for (; start <= end; start = addDays(start, 7)) {
    const bins = [];
    for (let row = 0; row < 7; row++) {
      const date = addDays(start, row);
      if (date > end) break;
      bins.push({ bin: row, count: level(minutesByDay.get(iso(date)) ?? 0), date });
    }
    columns.push({ bin: columns.length, bins });
  }
  return columns;
}

/** The newest `fit` weeks, then without leading weeks that would put two month labels on top of each other. */
export function visibleWeeks(columns: HeatmapColumn[], fit: number): HeatmapColumn[] {
  let shown = columns.slice(-fit);
  const month = (c: HeatmapColumn) => getHeatmapColumnMonthAnchor(c)?.getMonth();
  for (;;) {
    const next = shown.findIndex((c) => month(c) !== month(shown[0]));
    if (next < 0 || next >= 3) return shown;
    shown = shown.slice(next);
  }
}

/**
 * Our own reading for a square. Bklit's tooltip opens to one side of the square, which runs off a phone-width
 * card; this one sits above the square and stays between the card's sides. Nothing here clips it.
 */
function CellTip({ width, minutesByDay }: { width: number; minutesByDay: Map<string, number> }) {
  const { tooltipData } = useHeatmapInteraction();
  if (!tooltipData) return null;
  const minutes = minutesByDay.get(iso(tooltipData.date)) ?? 0;
  return (
    <div
      className="ui-pop pointer-events-none absolute -translate-y-full animate-[ui-fade-in_90ms_ease] !rounded-[12px] !px-3 !py-2 text-[12px] leading-4"
      style={{ width: TIP_WIDTH, left: Math.max(0, Math.min(width - TIP_WIDTH, tooltipData.x - TIP_WIDTH / 2)), top: tooltipData.y - 12 }}
    >
      <p className="text-dim">{tooltipData.date.toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric", year: "numeric" })}</p>
      <p className="ui-label">{minutes > 0 ? `${duration(minutes * 60)} counted` : "No counted time"}</p>
    </div>
  );
}

export function ActivityCalendar({ history, dailyTotals, today }: { history?: Entry[]; dailyTotals?: DayTotal[]; today: string }) {
  const box = useRef<HTMLDivElement>(null);
  const { width } = useElementSize(box, 100);
  if (dailyTotals) return <DailyActivityStrip dailyTotals={dailyTotals} today={today} />;

  const from = iso(addDays(fromIso(today), -364));
  const minutesByDay = new Map<string, number>();
  for (const e of history ?? []) {
    if (e.date >= from && e.date <= today) minutesByDay.set(e.date, (minutesByDay.get(e.date) ?? 0) + e.counted_s / 60);
  }
  const all = weeks(minutesByDay, today);
  const fit = Math.max(8, Math.floor((width - MARGIN.left - MARGIN.right) / MIN_PITCH));
  const columns = visibleWeeks(all, fit);
  const first = iso(columns[0].bins[0].date);
  const narrowed = fit < all.length;

  let busiest: [string, number] = ["", 0];
  for (const [day, m] of minutesByDay) if (day >= first && m > busiest[1]) busiest = [day, m];

  return (
    <div ref={box} className="min-w-0">
      {width > 0 && (
        <HeatmapInteractionProvider>
          <HeatmapInteractionBoundary>
            <div
              className="relative"
              role="img"
              aria-label={`Activity calendar from ${shortDate(first)} ${first.slice(0, 4)} to today.${busiest[0] ? ` Busiest day shown: ${shortDate(busiest[0])}, ${duration(busiest[1] * 60)}.` : " No counted time in these weeks."}`}
            >
              <HeatmapChart data={columns} gap={GAP} layout="fluid" margin={MARGIN}>
                <HeatmapCells hideGhostCells={false} />
                <HeatmapXAxis />
                <HeatmapYAxis tickFilter="odd" />
              </HeatmapChart>
              <CellTip width={width} minutesByDay={minutesByDay} />
            </div>
            <HeatmapLegend className="mt-3" />
          </HeatmapInteractionBoundary>
        </HeatmapInteractionProvider>
      )}
      <p className="ui-caption mt-2 !text-subtle">
        Showing {shortDate(first)}, {first.slice(0, 4)} to today.{narrowed && " This screen is too narrow for 12 months, so older weeks are left out."} Shades rank
        the days with counted time against each other over the last 12 months. The busiest day always has the strongest shade.
      </p>
      <div className="sr-only">
        <table>
          <caption>Counted time by day in the last 12 months</caption>
          <thead><tr><th scope="col">Date</th><th scope="col">Counted time</th></tr></thead>
          <tbody>
            {Array.from({ length: 365 }, (_, index) => {
              const date = iso(addDays(fromIso(today), index - 364));
              return <tr key={date}><th scope="row">{date}</th><td>{duration((minutesByDay.get(date) ?? 0) * 60)}</td></tr>;
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
}

function DailyActivityStrip({ dailyTotals, today }: { dailyTotals: DayTotal[]; today: string }) {
  const first = iso(addDays(fromIso(today), -29));
  const available = new Map(dailyTotals.map((day) => [day.date, day.counted_s]));
  const days = Array.from({ length: 30 }, (_, i) => {
    const date = iso(addDays(fromIso(first), i));
    return { date, seconds: available.get(date) ?? 0 };
  });
  const minutesByDay = new Map(days.map((day) => [day.date, day.seconds / 60]));
  const level = levels(minutesByDay);
  const [selected, setSelected] = useState(today);
  const selectedDay = days.find((day) => day.date === selected) ?? days[days.length - 1];
  const busiest = days.reduce((best, day) => day.seconds > best.seconds ? day : best, days[0]);

  return (
    <div className="activity-strip grid min-w-0 gap-4">
      <div className="grid w-fit grid-cols-5 gap-2 sm:grid-cols-10" role="group" aria-label="Last 30 days, oldest first">
        {days.map((day) => {
          const shade = level(day.seconds / 60);
          const label = `${fromIso(day.date).toLocaleDateString("en-US", { weekday: "long", month: "long", day: "numeric" })}: ${day.seconds > 0 ? `${duration(day.seconds)} counted` : "no counted time"}`;
          return (
            <button
              key={day.date}
              type="button"
              className="grid size-11 place-items-center rounded-(--r-sm) border text-[13px] font-semibold tabular-nums focus-visible:outline-2 focus-visible:outline-offset-2"
              style={{
                background: shade === 0 ? "var(--card-2)" : `color-mix(in srgb, var(--counted) ${shade * 20}%, var(--card-2))`,
                borderColor: selected === day.date ? "var(--ink)" : "var(--line-2)",
                color: shade >= 3 ? "var(--canvas)" : "var(--ink)",
              }}
              aria-label={label}
              aria-pressed={selected === day.date}
              title={label}
              onFocus={() => setSelected(day.date)}
              onClick={() => setSelected(day.date)}
            >
              {day.date.slice(-2)}
            </button>
          );
        })}
      </div>
      <div className="flex flex-wrap items-center gap-x-5 gap-y-2 text-[13px] text-dim" aria-label="Calendar legend">
        <span>Each square is one day</span>
        <span className="flex items-center gap-2">
          <i className="size-3 rounded-sm border border-line-2 bg-card-2" aria-hidden="true" /> No counted time
        </span>
        <span className="flex items-center gap-2">
          <i className="size-3 rounded-sm border border-line-2" style={{ background: "color-mix(in srgb, var(--counted) 80%, var(--card-2))" }} aria-hidden="true" />
          More counted time
        </span>
      </div>
      <p className="text-sm font-medium text-ink" role="status" aria-live="polite">
        {fromIso(selectedDay.date).toLocaleDateString("en-US", { weekday: "long", month: "short", day: "numeric" })}: {selectedDay.seconds > 0 ? `${duration(selectedDay.seconds)} counted` : "No counted time"}
      </p>
      {busiest.seconds > 0 && <p className="ui-caption">Busiest day in these 30 days: {shortDate(busiest.date)}, {duration(busiest.seconds)}.</p>}
      <div className="sr-only">
        <table>
          <caption>Counted time in the last 30 days</caption>
          <thead><tr><th scope="col">Date</th><th scope="col">Counted time</th></tr></thead>
          <tbody>
            {days.map((day) => <tr key={day.date}><th scope="row">{day.date}</th><td>{duration(day.seconds)}</td></tr>)}
          </tbody>
        </table>
      </div>
    </div>
  );
}

// The activity calendar: Bklit's heatmap, with the chart and its legend sharing one hover state.
// We cut the data to the user's today ourselves and turn Bklit's ghost cells off, because Bklit decides those
// from the browser's clock, which can be on another day than the user's timezone.
import { useRef } from "react";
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
import type { Entry } from "./types";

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
 * Sunday-first week columns over the 365 days ending today. Each square's count is its level, which is what the
 * heatmap colours by. The first column starts on a Sunday inside the window; the last one stops at today.
 */
export function weeks(minutesByDay: Map<string, number>, today: string): HeatmapColumn[] {
  const level = levels(minutesByDay);
  const end = fromIso(today);
  let start = addDays(end, -364);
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

export function ActivityCalendar({ history, today }: { history: Entry[]; today: string }) {
  const box = useRef<HTMLDivElement>(null);
  const { width } = useElementSize(box, 100);

  const from = iso(addDays(fromIso(today), -364));
  const minutesByDay = new Map<string, number>();
  for (const e of history) {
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
    </div>
  );
}

// "When you work": counted time by weekday and hour, over the chosen range and filters. Bklit's heatmap with the
// hours as its columns. It shows 24 hour columns where they fit; on a narrow screen each column is two hours.
//
// How it uses the heatmap, because it assumes a calendar:
//  - Bklit's rows are weekdays, Sunday first, and `weekStartDay={1}` rotates them to Monday first and labels them.
//    So every column is built with its bins in Sunday-first order.
//  - Each bin needs a date. Ours are made up and nothing reads them: the ghost cells that Bklit hides by comparing
//    dates are turned off, and the month axis and its tooltip are not used. We draw the hour labels and the reading.
import { useEffect, useRef } from "react";
import { useElementSize } from "@/components/charts/chart-parent-size";
import {
  HeatmapCells,
  HeatmapChart,
  type HeatmapColumn,
  HeatmapInteractionBoundary,
  HeatmapInteractionProvider,
  HeatmapLegend,
  HeatmapYAxis,
  useHeatmap,
  useHeatmapInteraction,
} from "@/components/charts/heatmap";
import { levels } from "./ActivityCalendar";
import { mergeHours, weekdayHours } from "./analytics";
import { duration } from "./format";
import type { Entry } from "./types";
import { EmptyState } from "./ui/EmptyState";

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MARGIN = { top: 22, right: 8, bottom: 0, left: 36 };
const GAP = 3;
const MIN_PITCH = 16; // cell plus gap, in pixels: below this the hours are put together two by two
const MAX_WIDTH = 760; // fluid squares would be too large on a wide screen
const TIP_WIDTH = 220;

const pad = (h: number) => String(h).padStart(2, "0");
const range = (column: number, step: number) => `${pad(column * step)}:00 to ${pad(column * step + step)}:00`;

/**
 * The heatmap's columns for a Monday-first grid of seconds. Each column holds its seven bins Sunday first, which is
 * what the heatmap expects, and `weekStartDay={1}` rotates them to Monday first. A bin's count is its shade, 0 to 4:
 * shades rank the cells that have counted time against each other, as the calendar's do. The dates are placeholders.
 */
export function gridColumns(seconds: number[][], step: number): HeatmapColumn[] {
  const level = levels(new Map(seconds.flatMap((row, r) => row.map((s, c) => [`${r}-${c}`, s / 60] as const))));
  return seconds[0].map((_, c) => ({
    bin: c,
    bins: Array.from({ length: 7 }, (_, i) => ({ bin: i, count: level(seconds[(i + 6) % 7][c] / 60), date: new Date(2023, 0, 1 + i, c * step) })),
  }));
}

/** Hour labels above the columns, drawn inside the chart so they follow its cell size. Every label marks where its column starts. */
function HourLabels({ step }: { step: number }) {
  const { xScale, data } = useHeatmap();
  const every = step === 1 ? 3 : 2;
  return (
    <g aria-hidden="true" pointerEvents="none">
      {data.map((_, c) =>
        c % every === 0 ? (
          <text key={c} x={xScale(c)} y={-8} fontSize={12} fill="var(--chart-label)">
            {pad(c * step)}
          </text>
        ) : null,
      )}
    </g>
  );
}

/** The reading for the cell under the pointer. It sits above the cell and stays between the card's sides. */
function CellTip({ width, step, seconds }: { width: number; step: number; seconds: number[][] }) {
  const { tooltipData } = useHeatmapInteraction();
  if (!tooltipData) return null;
  const s = seconds[tooltipData.row]?.[tooltipData.column] ?? 0;
  return (
    <div
      className="ui-pop pointer-events-none absolute -translate-y-full animate-[ui-fade-in_90ms_ease] !rounded-[12px] !px-3 !py-2 text-[12px] leading-4"
      style={{ width: TIP_WIDTH, left: Math.max(0, Math.min(width - TIP_WIDTH, tooltipData.x - TIP_WIDTH / 2)), top: tooltipData.y - 12 }}
    >
      <span className="text-dim">
        {DAYS[tooltipData.row]} {range(tooltipData.column, step)}:{" "}
      </span>
      <b className="ui-label whitespace-nowrap">{s > 0 ? `${duration(s)} counted` : "no counted time"}</b>
    </div>
  );
}

/** The chart, with a tap handler: on a touch screen the pointer "leaves" as the finger lifts, which closes the hover reading. */
function Plot({ width, step, columns, seconds }: { width: number; step: number; columns: HeatmapColumn[]; seconds: number[][] }) {
  const { setHoveredCell, setTooltipData, clearInteraction } = useHeatmapInteraction();
  const box = useRef<HTMLDivElement>(null);
  const pitch = (width - MARGIN.left - MARGIN.right) / columns.length;

  useEffect(() => {
    const away = (e: PointerEvent) => {
      if (!box.current?.contains(e.target as Node)) clearInteraction();
    };
    document.addEventListener("pointerdown", away);
    return () => document.removeEventListener("pointerdown", away);
  }, [clearInteraction]);

  const tap = (e: React.MouseEvent<HTMLDivElement>) => {
    const at = e.currentTarget.getBoundingClientRect();
    const column = Math.floor((e.clientX - at.left - MARGIN.left) / pitch);
    const row = Math.floor((e.clientY - at.top - MARGIN.top) / pitch);
    if (column < 0 || column >= columns.length || row < 0 || row > 6) return;
    setHoveredCell({ column, row });
    setTooltipData({
      column,
      row,
      count: columns[column].bins[(row + 1) % 7]?.count ?? 0,
      date: columns[column].bins[0].date,
      x: MARGIN.left + column * pitch + pitch / 2,
      y: MARGIN.top + row * pitch + pitch / 2,
    });
  };

  return (
    <div ref={box} className="relative" onClick={tap}>
      <HeatmapChart key={step} data={columns} gap={GAP} layout="fluid" margin={MARGIN} weekStartDay={1}>
        <HeatmapCells hideGhostCells={false} />
        <HourLabels step={step} />
        <HeatmapYAxis tickFilter="all" />
      </HeatmapChart>
      <CellTip width={width} step={step} seconds={seconds} />
    </div>
  );
}

export function WeekHourGrid({ entries }: { entries: Entry[] | undefined }) {
  const box = useRef<HTMLDivElement>(null);
  const { width } = useElementSize(box, 100);

  if (entries === undefined) {
    return <EmptyState title="Hourly rhythm needs more detail" text="Daily totals show how much time you spent, but not when during the day. A detailed activity timeline will fill in this view." />;
  }

  const hourly = weekdayHours(entries);
  let best = { row: 0, hour: 0, seconds: 0 };
  hourly.forEach((row, r) => row.forEach((s, h) => s > best.seconds && (best = { row: r, hour: h, seconds: s })));
  // The measured box is always rendered, so the width is known whenever there is something to draw.
  const empty = best.seconds === 0;

  const step = (Math.min(width, MAX_WIDTH) - MARGIN.left - MARGIN.right) / 24 < MIN_PITCH ? 2 : 1;
  const seconds = mergeHours(hourly, step);

  const columns = gridColumns(seconds, step);

  if (empty) {
    return (
      <div ref={box}>
        <EmptyState title="No counted time" text="Nothing in this range with these filters." />
      </div>
    );
  }

  return (
    <div className="min-w-0">
      <div ref={box} className="min-w-0 max-w-[760px]">
        {width > 0 && (
          <HeatmapInteractionProvider>
            <HeatmapInteractionBoundary>
              <div
                role="img"
                aria-label={`Counted time by weekday and hour. Busiest: ${DAYS[best.row]} ${pad(best.hour)}:00 to ${pad(best.hour + 1)}:00, ${duration(best.seconds)} in total. The table below has every hour.`}
              >
                <Plot width={Math.min(width, MAX_WIDTH)} step={step} columns={columns} seconds={seconds} />
              </div>
              <HeatmapLegend className="mt-3" />
            </HeatmapInteractionBoundary>
          </HeatmapInteractionProvider>
        )}
      </div>
      <p className="ui-caption mt-2 !text-subtle">
        Hours are in your timezone.{step === 2 && " On this screen each column is two hours."} Shades rank the cells that have counted time against each other.
        The busiest cell always has the strongest shade.
      </p>
      {/* The table is for screen readers. The wrapper keeps its width from widening the page. */}
      <div className="sr-only">
      <table>
        <caption>Counted time for each weekday and hour</caption>
        <thead>
          <tr>
            <th scope="col">Day</th>
            {hourly[0].map((_, h) => (
              <th key={h} scope="col">{`${pad(h)}:00`}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {hourly.map((row, r) => (
            <tr key={DAYS[r]}>
              <th scope="row">{DAYS[r]}</th>
              {row.map((s, h) => (
                <td key={h}>{duration(s)}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
      </div>
    </div>
  );
}

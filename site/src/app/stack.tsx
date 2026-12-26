// Value labels and tick steps for the Bklit charts.
import { useChartStable } from "@/components/charts/chart-context";
import { duration } from "./format";

// Steps that read well on a time scale: whole minutes up to half an hour, then whole hours.
const TIME_STEPS = [1, 2, 5, 10, 15, 30, ...[1, 2, 3, 4, 5, 6, 8, 10, 12, 15, 20, 25, 40, 50, 100, 200, 250, 500, 1000, 2000].map((h) => h * 60)];
const COUNT_STEPS = [1, 2, 5, 10, 20, 25, 50, 100, 200, 250, 500, 1000, 2000, 5000, 10000];

/** Up to four ticks above zero, no higher than `max`. */
function stepped(max: number, steps: number[]): number[] {
  const step = steps.find((s) => max / s <= 4) ?? Math.ceil(max / 4);
  return Array.from({ length: Math.floor(max / step) }, (_, i) => (i + 1) * step);
}

/** Ticks for a chart whose values are minutes. */
export const minuteTicks = (maxMinutes: number) => stepped(maxMinutes, TIME_STEPS);
/** Ticks for a chart of whole numbers. */
export const countTicks = (max: number) => stepped(max, COUNT_STEPS);
export const minutesText = (m: number) => (m >= 60 && m % 60 === 0 ? `${m / 60}h` : duration(m * 60));

/**
 * Value labels and their lines, drawn inside a Bklit bar or area chart (give it a left margin of about 44px).
 * `values` fixes which ones to draw; otherwise the scale picks a few.
 */
export function ValueTicks({ format, values }: { format: (value: number) => string; values?: number[] }) {
  const { yScale, innerWidth } = useChartStable();
  // d3-scale ships no types, so the scale's ticks are stated here.
  const ticks: number[] = values ?? yScale.ticks(4).filter((v: number) => v > 0);
  return (
    <g aria-hidden="true" pointerEvents="none">
      {ticks.map((v) => (
        <g key={v} transform={`translate(0,${yScale(v) ?? 0})`}>
          <line x1={0} x2={innerWidth} stroke="var(--chart-grid)" />
          <text x={-6} dy="0.32em" textAnchor="end" fontSize={11} fill="var(--chart-label)">
            {format(v)}
          </text>
        </g>
      ))}
    </g>
  );
}
// Bklit sorts chart children by name. As an axis, the labels stay outside the area chart's reveal clip, which
// would otherwise cut off their left edge.
ValueTicks.displayName = "YAxis";

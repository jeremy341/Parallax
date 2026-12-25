// The three categories of the time graphs: their names, colours, legend and scale labels.
// (1) and (2) count. (3) does not. Counted = 1 + 2. Agent ran = 2 + 3. The three are never totalled.
import { useChartStable } from "@/components/charts/chart-context";
import { COLOURS, duration } from "./format";

export type StackKey = "solo" | "together" | "agentOnly";

// `colour` fills the SVG bars; `swatch` is the same look for HTML.
export const STACK: { key: StackKey; label: string; colour: string; swatch?: string; counts: boolean }[] = [
  // In stack order, bottom to top.
  { key: "solo", label: "You, no agent", colour: COLOURS.you, counts: true },
  { key: "together", label: "You, agent running", colour: "var(--accent-deep)", counts: true },
  { key: "agentOnly", label: "Agent only", colour: "url(#px-hatch)", swatch: "var(--hatch-fill)", counts: false },
];

export const OVERLAP_NOTE = "“Agent running” only means an agent turn ran during that counted time.";

/** A grouped legend. Pressing an item shows only that category; pressing it again shows everything. */
export function StackLegend({ seconds, only, onChange }: { seconds: Record<StackKey, number>; only: StackKey | null; onChange: (next: StackKey | null) => void }) {
  return (
    <div className="flex flex-wrap items-end gap-x-5 gap-y-2">
      {[true, false].map((counts) => {
        const title = counts ? "Counts" : "Doesn't count";
        return (
          <div key={title} role="group" aria-label={title} className="min-w-0">
            <p className="mb-1 text-[12px] leading-4 text-subtle">{title}</p>
            <div className="flex flex-wrap gap-1.5">
              {STACK.filter((s) => s.counts === counts).map((s) => (
                <button
                  key={s.key}
                  type="button"
                  aria-pressed={only === s.key}
                  disabled={seconds[s.key] === 0 && only !== s.key}
                  onClick={() => onChange(only === s.key ? null : s.key)}
                  className="inline-flex min-h-8 items-center gap-2 rounded-[10px] bg-card-2 px-2.5 text-[13px] leading-4 hover:bg-line disabled:cursor-default disabled:hover:bg-card-2 aria-pressed:bg-accent-tint aria-pressed:shadow-[inset_0_0_0_1px_var(--line-2)] max-sm:min-h-10 pointer-coarse:min-h-10"
                >
                  <i aria-hidden="true" className={`size-2.5 flex-none rounded-[3px] ${only !== null && only !== s.key ? "opacity-30" : ""}`} style={{ background: s.swatch ?? s.colour }} />
                  <span className={only !== null && only !== s.key ? "text-dim" : ""}>{s.label}</span>
                  <b className="font-semibold tabular-nums">{duration(seconds[s.key])}</b>
                </button>
              ))}
            </div>
          </div>
        );
      })}
    </div>
  );
}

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
  const ticks = values ?? yScale.ticks(4).filter((v) => v > 0);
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

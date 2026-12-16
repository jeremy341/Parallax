// Days or weeks in the same three categories as Today. When the split is not reported, counted time and agent
// runtime are shown side by side instead, with the reason.
import { useState } from "react";
import { Bar } from "@/components/charts/bar";
import { BarChart } from "@/components/charts/bar-chart";
import { BarXAxis } from "@/components/charts/bar-x-axis";
import { ChartTooltip } from "@/components/charts/tooltip";
import { duration, shortDate } from "./format";
import { DaysChart } from "./parts";
import { OVERLAP_NOTE, STACK, StackLegend, ValueTicks, type StackKey } from "./stack";
import type { DayTotal } from "./types";
import { EmptyState } from "./ui/EmptyState";

type SplitDay = DayTotal & { together_s: number };

const isSplit = (d: DayTotal): d is SplitDay => d.together_s !== undefined;

const parts = (d: SplitDay): Record<StackKey, number> => ({
  solo: Math.max(0, d.counted_s - d.together_s),
  together: d.together_s,
  agentOnly: Math.max(0, d.agent_s - d.together_s),
});

const hoursText = (h: number) => (Number.isInteger(h) ? `${h}h` : duration(Math.round(h * 3600)));

/** `weekly`: each row is a week, named by its first date in the range. */
export function TimeByDay({ days, weekly = false }: { days: DayTotal[]; weekly?: boolean }) {
  if (!days.every(isSplit)) {
    return (
      <div className="grid gap-3">
        <DaysChart days={days} />
        <p className="ui-caption !text-subtle">
          The split isn't reported for this time, so counted time and agent runtime are shown side by side, never added.
        </p>
      </div>
    );
  }
  return <Stacked days={days} weekly={weekly} />;
}

function Stacked({ days, weekly }: { days: SplitDay[]; weekly: boolean }) {
  const [only, setOnly] = useState<StackKey | null>(null);
  const seconds: Record<StackKey, number> = { solo: 0, together: 0, agentOnly: 0 };
  // Bars are in hours. A hidden category keeps its Bar and is drawn as zero.
  const data = days.map((d) => {
    const values = parts(d);
    const row: Record<string, unknown> = { label: shortDate(d.date), values };
    for (const s of STACK) {
      seconds[s.key] += values[s.key];
      row[s.key] = only !== null && only !== s.key ? 0 : values[s.key] / 3600;
    }
    return row;
  });
  const visible = data.some((row) => STACK.some((s) => (row[s.key] as number) > 0));

  return (
    <div className="grid min-w-0 gap-3">
      <StackLegend seconds={seconds} only={only} onChange={setOnly} />
      {!visible ? (
        <EmptyState title="Nothing to draw" text="There is no time of this kind here." />
      ) : (
        <div
          className="h-[260px]"
          role="img"
          aria-label={`Time by ${weekly ? "week" : "day"}. ${STACK.map((s) => `${s.label} ${duration(seconds[s.key])}`).join(", ")}.`}
        >
          <BarChart data={data} xDataKey="label" aspectRatio="auto" className="h-full" stacked barGap={0.25} margin={{ top: 8, right: 0, bottom: 28, left: 44 }}>
            <ValueTicks format={hoursText} />
            {STACK.map((s) => (
              <Bar key={s.key} dataKey={s.key} fill={s.colour} lineCap={0} fadedOpacity={0.45} />
            ))}
            <BarXAxis maxLabels={6} />
            <ChartTooltip
              showDatePill={false}
              showDots={false}
              content={({ point }) => {
                const values = point.values as Record<StackKey, number>;
                return (
                  <div className="grid min-w-[172px] gap-1 px-3 py-2.5 text-[12px] leading-4 text-ink">
                    <p className="text-subtle">{weekly ? `Week from ${point.label as string}` : (point.label as string)}</p>
                    {STACK.map((s) => (
                      <span key={s.key} className="flex items-center gap-[7px]">
                        <i className="size-2 flex-none rounded-[3px]" style={{ background: s.swatch ?? s.colour }} />
                        {s.label}
                        <b className="ml-auto pl-3 font-semibold tabular-nums">{duration(values[s.key])}</b>
                      </span>
                    ))}
                    <p className="mt-0.5 border-t border-line pt-1.5 font-semibold">Counted: {duration(values.solo + values.together)}</p>
                  </div>
                );
              }}
            />
          </BarChart>
        </div>
      )}
      <p className="ui-caption !text-subtle">{OVERLAP_NOTE}</p>
    </div>
  );
}

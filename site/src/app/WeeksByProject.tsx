// "Weeks by project": counted time per Monday-start week, stacked by project, in hours. Agent runtime is not in it.
import { useProjectLabel } from "./ProjectIdentity";
import { useMemo, useState } from "react";
import { Bar } from "@/components/charts/bar";
import { BarChart } from "@/components/charts/bar-chart";
import { BarXAxis } from "@/components/charts/bar-x-axis";
import { ChartTooltip } from "@/components/charts/tooltip";
import { weeksByProject, type ProjectWeek } from "./analytics";
import { duration, shortDate } from "./format";
import { ValueTicks } from "./stack";
import type { Entry } from "./types";
import { EmptyState } from "./ui/EmptyState";

const hoursText = (h: number) => (Number.isInteger(h) ? `${h}h` : duration(Math.round(h * 3600)));


/** Says when the first or last week has fewer than seven of its days in the range. */
export function partialNote(weeks: ProjectWeek[]): string {
  const first = weeks[0];
  const last = weeks[weeks.length - 1];
  if (!first) return "";
  if (weeks.length === 1) return first.days < 7 ? `Only ${first.days} of this week's 7 days ${first.days === 1 ? "is" : "are"} in this range.` : "";
  const notes = [
    first.days < 7 && `The first week has ${first.days} of its 7 days in this range.`,
    last.days < 7 && `The last week has ${last.days} of its 7 days in this range.`,
  ];
  return notes.filter(Boolean).join(" ");
}

export function WeeksByProject({ entries, dates, order }: { entries: Entry[]; dates: string[]; order: string[] }) {
  const projectName = useProjectLabel();
  const split = useMemo(() => weeksByProject(entries, dates, order), [entries, dates, order]);
  // The isolated project is kept by name. It only counts while it is still in the chart.
  const [only, setOnly] = useState<string | null>(null);

  if (!split) return <EmptyState title="No counted time" text="No counted time matches this range and these filters." />;
  const { series, weeks } = split;
  const active = only !== null && series.some((s) => s.id === only) ? only : null;

  const data = weeks.map((w) => {
    const row: Record<string, unknown> = { label: shortDate(w.monday), week: w };
    series.forEach((s, i) => {
      row[s.key] = active !== null && active !== s.id ? 0 : w.seconds[i] / 3600;
    });
    return row;
  });
  const note = partialNote(weeks);
  // One or two bars would fill the card, so they get more room around them.
  const barGap = weeks.length === 1 ? 0.78 : weeks.length < 4 ? 0.55 : 0.25;

  return (
    <div className="grid min-w-0 gap-3">
      <div className="flex flex-wrap gap-1.5" role="group" aria-label="Show one project">
        {series.map((s) => (
          <button
            key={s.key}
            type="button"
            aria-pressed={active === s.id}
            onClick={() => setOnly(active === s.id ? null : s.id)}
            className="inline-flex min-h-8 max-w-full items-center gap-2 rounded-[10px] bg-[rgba(255,255,255,.06)] px-2.5 text-[13px] leading-4 hover:bg-[rgba(255,255,255,.1)] aria-pressed:bg-[rgba(255,255,255,.14)] aria-pressed:shadow-[inset_0_0_0_1px_var(--line-2)] max-sm:min-h-10 pointer-coarse:min-h-10"
          >
            <i aria-hidden="true" className={`size-2.5 flex-none rounded-[3px] ${active !== null && active !== s.id ? "opacity-30" : ""}`} style={{ background: s.colour }} />
            <span className={`min-w-0 truncate ${active !== null && active !== s.id ? "text-dim" : ""}`}>{projectName(s.name)}</span>
            <b className="flex-none font-semibold tabular-nums">{duration(s.seconds)}</b>
          </button>
        ))}
      </div>
      <div
        className="h-[260px]"
        role="img"
        aria-label={`Counted time per week by project, from the week of ${shortDate(weeks[0].monday)} to the week of ${shortDate(weeks[weeks.length - 1].monday)}. ${series
          .map((s) => `${projectName(s.name)} ${duration(s.seconds)}`)
          .join(", ")}.`}
      >
        <BarChart data={data} xDataKey="label" aspectRatio="auto" className="h-full" stacked barGap={barGap} margin={{ top: 8, right: 0, bottom: 28, left: 44 }}>
          <ValueTicks format={hoursText} />
          {series.map((s) => (
            <Bar key={s.key} dataKey={s.key} fill={s.colour} lineCap={0} fadedOpacity={0.45} />
          ))}
          <BarXAxis maxLabels={6} />
          <ChartTooltip
            showDatePill={false}
            showDots={false}
            content={({ point }) => {
              const week = point.week as ProjectWeek;
              return (
                <div className="grid min-w-[172px] max-w-[260px] gap-1 px-3 py-2.5 text-[12px] leading-4 text-ink">
                  <p className="text-subtle">
                    Week of {shortDate(week.monday)}
                    {week.days < 7 && `, ${week.days} of 7 days in range`}
                  </p>
                  {series.map((s, i) =>
                    week.seconds[i] > 0 ? (
                      <span key={s.key} className="flex items-center gap-[7px]">
                        <i className="size-2 flex-none rounded-[3px]" style={{ background: s.colour }} />
                        <span className="min-w-0 truncate">{projectName(s.name)}</span>
                        <b className="ml-auto flex-none pl-3 font-semibold tabular-nums">{duration(week.seconds[i])}</b>
                      </span>
                    ) : null,
                  )}
                  <p className="mt-0.5 border-t border-line pt-1.5 font-semibold">{week.total > 0 ? `Counted: ${duration(week.total)}` : "No counted time"}</p>
                </div>
              );
            }}
          />
        </BarChart>
      </div>
      {note && <p className="ui-caption !text-subtle">{note}</p>}
    </div>
  );
}

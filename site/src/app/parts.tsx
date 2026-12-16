// Pieces both pages use: a card with a heading, one headline figure, a ranked list, and the 30-day chart.
import type { ReactNode } from "react";
import { Bar } from "@/components/charts/bar";
import { BarChart } from "@/components/charts/bar-chart";
import { BarXAxis } from "@/components/charts/bar-x-axis";
import { Grid } from "@/components/charts/grid";
import { ChartTooltip } from "@/components/charts/tooltip";
import { Tip } from "../components/graphs/Tip";
import { card } from "../components/ui";
import { duration, shortDate } from "./format";
import type { DayTotal } from "./types";

export function Panel({ title, note, children, className = "" }: { title: string; note?: string; children: ReactNode; className?: string }) {
  return (
    <section className={`${card} min-w-0 p-5 ${className}`}>
      <h2 className="text-[17px] font-bold tracking-[-.015em]">{title}</h2>
      {note && <p className="mt-1 text-[14px] text-dim">{note}</p>}
      <div className="mt-4">{children}</div>
    </section>
  );
}

export function Figure({ label, value, note }: { label: string; value: string; note?: string }) {
  return (
    <div className={`${card} min-w-0 p-5`}>
      <p className="text-[13px] text-dim">{label}</p>
      <p className="mt-1 text-[28px] leading-tight font-semibold tracking-[-.02em] tabular-nums">{value}</p>
      {note && <p className="mt-1 text-[13px] text-subtle">{note}</p>}
    </div>
  );
}

export interface Row {
  key: string;
  label: string;
  seconds: number;
  href?: string;
  color?: string;
  note?: string;
}

/** A ranked list with a bar behind each row. The bar shows size against the largest row. */
export function BarList({ rows, empty }: { rows: Row[]; empty: string }) {
  if (!rows.length) return <p className="text-[14px] text-dim">{empty}</p>;
  const max = Math.max(...rows.map((r) => r.seconds), 1);
  return (
    <ul className="grid gap-3">
      {rows.map((r) => (
        <li key={r.key}>
          <div className="flex items-baseline justify-between gap-3 text-[14px]">
            {r.href ? (
              <a className="truncate font-semibold underline-offset-4 hover:underline" href={r.href}>{r.label}</a>
            ) : (
              <span className="truncate font-semibold">{r.label}</span>
            )}
            <span className="shrink-0 font-mono text-[13px] text-dim">{duration(r.seconds)}</span>
          </div>
          <div className="mt-1.5 h-1.5 rounded-full bg-card-2">
            <div className="h-full rounded-full" style={{ width: `${(r.seconds / max) * 100}%`, background: r.color ?? "var(--counted)" }} />
          </div>
          {r.note && <p className="mt-1 text-[12px] text-subtle">{r.note}</p>}
        </li>
      ))}
    </ul>
  );
}

/** Counted time and agent runtime per day, side by side. They are separate measures and are never stacked or added. */
export function DaysChart({ days }: { days: DayTotal[] }) {
  const data = days.map((d) => ({ day: shortDate(d.date), counted: Math.round(d.counted_s / 60), agent: Math.round(d.agent_s / 60) }));
  const best = Math.max(...data.map((d) => d.counted));
  // The bar chart cannot draw a series that is zero on every day, so say it in words.
  if (data.every((d) => d.counted === 0 && d.agent === 0)) {
    return <p className="text-[14px] text-dim">Nothing in the last {data.length} days.</p>;
  }
  return (
    <>
      <div className="mb-3 flex flex-wrap gap-x-5 gap-y-1 text-[13px] text-dim">
        <span className="flex items-center gap-2"><i className="size-2.5 rounded-sm bg-counted" />Counted</span>
        <span className="flex items-center gap-2"><i className="size-2.5 rounded-sm" style={{ background: "var(--hatch-fill)" }} />Agent running (not added)</span>
      </div>
      <div className="h-[240px]" role="img" aria-label={`Counted time and agent runtime for the last ${data.length} days. The most counted time in one day is ${duration(best * 60)}.`}>
        <BarChart data={data} xDataKey="day" aspectRatio="auto" className="h-full" barGap={0.25} margin={{ top: 8, right: 0, bottom: 28, left: 0 }}>
          <Grid horizontal numTicksRows={4} />
          <Bar dataKey="counted" fill="var(--counted)" lineCap={4} />
          <Bar dataKey="agent" fill="url(#px-hatch)" lineCap={4} />
          <BarXAxis maxLabels={6} />
          <ChartTooltip
            showDatePill={false}
            showDots={false}
            content={({ point }) => (
              <Tip
                title={point.day as string}
                rows={[
                  { name: "Counted", colour: "var(--counted)", minutes: point.counted as number },
                  { name: "Agent running", colour: "var(--hatch-fill)", minutes: point.agent as number },
                ]}
              />
            )}
          />
        </BarChart>
      </div>
    </>
  );
}

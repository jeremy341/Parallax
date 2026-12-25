// Prompts: how many prompts were sent in the range, per day and per tool, and how long they were in words.
// The server counts prompts for one project at a time, so this page filters by project only.
import { Bar } from "@/components/charts/bar";
import { BarChart } from "@/components/charts/bar-chart";
import { BarXAxis } from "@/components/charts/bar-x-axis";
import { ChartTooltip } from "@/components/charts/tooltip";
import type { ViewProps } from "./AnalyticsFrame";
import { usePrompts } from "./api";
import { shortDate } from "./format";
import { Gate } from "./Shell";
import { countTicks, ValueTicks } from "./stack";
import type { Prompts as PromptsData } from "./types";
import { EmptyState } from "./ui/EmptyState";
import { StatTile } from "./ui/StatTile";
import { Widget } from "./ui/Widget";

const NOT_REPORTED = "Not reported";
const count = (n: number) => n.toLocaleString("en-US");

export default function PromptsView({ dates, filters }: ViewProps) {
  const chosen = filters.project ?? [];
  // The server takes one project name and has no value for "no project", so only a single named project is asked for.
  const pickable = chosen.length <= 1 && !chosen.includes("");
  const load = usePrompts(dates[0] ?? "", dates[dates.length - 1] ?? "", pickable && chosen.length === 1 ? chosen[0] : null);
  const ignored = (["language", "editor", "os"] as const).some((key) => (filters[key]?.length ?? 0) > 0);

  if (!pickable) {
    return (
      <div className="grid min-w-0 gap-3">
        <div className="grid gap-3 sm:grid-cols-3">
          <StatTile label="Prompts" value={NOT_REPORTED} note="Choose one project to view prompt totals." />
          <StatTile label="Average prompt length" value={NOT_REPORTED} note="Choose one project to view prompt totals." />
          <StatTile label="Tools that sent prompts" value={NOT_REPORTED} note="Choose one project to view prompt totals." />
        </div>
        <Widget title="Prompts per day">
          <EmptyState title="Choose one project" text="Prompt totals are reported one project at a time. Pick one project or clear the project filter." />
        </Widget>
        <Widget title="Prompts per tool">
          <EmptyState title="Choose one project" text="Tool totals will appear for the selected project when connected editors report prompt counts." />
        </Widget>
      </div>
    );
  }
  return (
    <Gate load={load}>
      {(data) => (
        <div className="grid min-w-0 gap-3">
          {ignored && <p className="ui-caption">Prompts are filtered by project only. The language, editor and system filters do not apply here.</p>}
          <Tiles data={data} />
          <Widget title="Prompts per day" meta="Every date in the range, oldest first.">
            <PerDay data={data} />
          </Widget>
          <Widget title="Prompts per tool" meta="Largest first.">
            <PerTool data={data} />
          </Widget>
        </div>
      )}
    </Gate>
  );
}

function Tiles({ data }: { data: PromptsData }) {
  const total = data.reported && data.total_prompts !== null ? count(data.total_prompts) : NOT_REPORTED;
  const words = data.reported && data.avg_words !== null ? `${Math.round(data.avg_words * 10) / 10} words` : NOT_REPORTED;
  const tools = data.reported ? String(data.per_tool.filter((t) => t.prompts > 0).length) : NOT_REPORTED;
  return (
    <div className="grid gap-3 sm:grid-cols-3">
      <StatTile label="Prompts" value={total} note={`${shortDate(data.from)} to ${shortDate(data.to)}`} />
      <StatTile label="Average prompt length" value={words} note={data.avg_words === null ? (data.reported ? "No word counts were reported." : "No prompt data for this range.") : "Words per prompt."} />
      <StatTile label="Tools that sent prompts" value={tools} note={!data.reported ? "No prompt data for this range." : undefined} />
    </div>
  );
}

function PerDay({ data }: { data: PromptsData }) {
  if (!data.reported) return <EmptyState title={NOT_REPORTED} text="Daily prompt totals will appear when a connected editor reports them." />;
  const rows = data.per_day.map((d) => ({ day: shortDate(d.date), prompts: d.prompts }));
  if (rows.every((r) => r.prompts === 0)) return <EmptyState title="No prompts" text="No prompts were sent in this range." />;
  const most = Math.max(...rows.map((r) => r.prompts));
  return (
    <div className="grid min-w-0 gap-2">
      <p className="flex items-center gap-2 ui-caption"><i className="size-2.5 rounded-sm bg-counted" aria-hidden="true" />Prompts</p>
      <div className="h-[240px]" role="img" aria-label={`Prompts per day from ${shortDate(data.from)} to ${shortDate(data.to)}. The most in one day is ${count(most)}.`}>
        <BarChart data={rows} xDataKey="day" aspectRatio="auto" className="h-full" barGap={0.25} margin={{ top: 8, right: 0, bottom: 28, left: 44 }}>
          <ValueTicks format={count} values={countTicks(most)} />
          <Bar dataKey="prompts" fill="var(--counted)" lineCap={4} />
          <BarXAxis maxLabels={6} />
          <ChartTooltip
            showDatePill={false}
            showDots={false}
            content={({ point }) => (
              <div className="grid min-w-[140px] gap-1 px-3 py-2.5 text-[12px] text-ink">
                <p className="text-subtle">{point.day as string}</p>
                <p>
                  <b className="tabular-nums">{count(point.prompts as number)}</b> prompts
                </p>
              </div>
            )}
          />
        </BarChart>
      </div>
      <div className="sr-only">
        <table>
          <caption>Prompts per day</caption>
          <thead><tr><th scope="col">Date</th><th scope="col">Prompts</th></tr></thead>
          <tbody>{data.per_day.map((day) => <tr key={day.date}><th scope="row">{day.date}</th><td>{count(day.prompts)}</td></tr>)}</tbody>
        </table>
      </div>
    </div>
  );
}

function PerTool({ data }: { data: PromptsData }) {
  if (!data.reported) return <EmptyState title={NOT_REPORTED} text="Tool totals will appear when a connected editor reports prompt counts." />;
  const rows = [...data.per_tool].sort((a, b) => b.prompts - a.prompts);
  if (rows.length === 0) return <p className="text-[14px] text-dim">No tool sent prompts in this range.</p>;
  const max = Math.max(...rows.map((r) => r.prompts), 1);
  return (
    <ul className="grid gap-3">
      {rows.map((r) => (
        <li key={r.id}>
          <div className="flex items-baseline justify-between gap-3 text-[14px]">
            <span className="truncate font-semibold">{r.name}</span>
            <span className="shrink-0 font-mono text-[13px] text-dim tabular-nums">{count(r.prompts)}</span>
          </div>
          <div className="mt-1.5 h-1.5 rounded-full bg-card-2">
            <div className="h-full rounded-full" style={{ width: `${(r.prompts / max) * 100}%`, background: "var(--counted)" }} />
          </div>
        </li>
      ))}
    </ul>
  );
}

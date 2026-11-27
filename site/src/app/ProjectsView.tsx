import { useState } from "react";
import { PieCenter } from "@/components/charts/pie-center";
import { PieChart } from "@/components/charts/pie-chart";
import type { PieData } from "@/components/charts/pie-context";
import { PieSlice } from "@/components/charts/pie-slice";
import { colourMap, MAX_SLICES, OTHER_COLOUR, total, totalsBy } from "./analytics";
import { useProjectLabel } from "./ProjectIdentity";
import { projectHref } from "./api";
import type { ViewProps } from "./AnalyticsFrame";
import { COLOURS, duration } from "./format";
import { BarList } from "./parts";
import type { Entry } from "./types";
import { DataTable, SortHeader } from "./ui/DataTable";
import { EmptyState } from "./ui/EmptyState";
import { Widget } from "./ui/Widget";

/** One project's row. `agent_s` undefined is "not reported", and `language` undefined is "not reported" too. */
interface ProjectRow {
  name: string;
  counted_s: number;
  agent_s?: number;
  language?: string;
}



export default function ProjectsView({ data, entries }: ViewProps) {
  if (entries === undefined) {
    const rows: ProjectRow[] = data.projects.map((p) => ({ name: p.name, counted_s: p.seconds, agent_s: p.agent_s }));
    return (
      <Widget title="All projects" meta="Totals for the last 30 days.">
        {rows.length ? <ProjectTable rows={rows} /> : <EmptyState title="No projects in the last 30 days" />}
      </Widget>
    );
  }
  return <ProjectsHistory entries={entries} order={totalsBy(data.history ?? [], "project").map((t) => t.name)} />;
}

/** The language with the most counted time in a project. "" means not reported, so it is skipped. */
function mainLanguage(list: Entry[]): string {
  const seconds = new Map<string, number>();
  for (const e of list) {
    if (e.language) seconds.set(e.language, (seconds.get(e.language) ?? 0) + e.counted_s);
  }
  let best = "";
  let bestSeconds = 0;
  for (const [language, s] of seconds) {
    if (s > bestSeconds) {
      best = language;
      bestSeconds = s;
    }
  }
  return best || "Not reported";
}

function ProjectsHistory({ entries, order }: { entries: Entry[]; order: string[] }) {
  const projectName = useProjectLabel();
  const sum = total(entries);
  if (sum.counted_s === 0 && sum.agent_s === 0) {
    return <EmptyState title="Nothing in this range" text="No time matches this range and these filters." />;
  }

  const byProject = new Map<string, Entry[]>();
  for (const e of entries) {
    const list = byProject.get(e.project);
    if (list) list.push(e);
    else byProject.set(e.project, [e]);
  }
  const rows: ProjectRow[] = totalsBy(entries, "project").map((t) => ({
    name: t.name,
    counted_s: t.counted_s,
    agent_s: t.agent_s,
    language: mainLanguage(byProject.get(t.name) ?? []),
  }));

  const counted = rows.filter((r) => r.counted_s > 0);
  const own = counted.length > MAX_SLICES ? 5 : counted.length;
  const top = counted.slice(0, own);
  const restSeconds = counted.slice(own).reduce((s, r) => s + r.counted_s, 0);
  const colours = colourMap(top.map((r) => r.name), order);
  const slices: PieData[] = top.map((r) => ({ label: projectName(r.name), value: r.counted_s, color: colours.get(r.name)! }));
  if (restSeconds > 0) slices.push({ label: "Other", value: restSeconds, color: OTHER_COLOUR });

  const agentRows = rows
    .filter((r) => (r.agent_s ?? 0) > 0)
    .sort((a, b) => (b.agent_s ?? 0) - (a.agent_s ?? 0))
    .map((r) => ({ key: r.name, label: projectName(r.name), seconds: r.agent_s ?? 0, color: COLOURS.agent }));

  return (
    <div className="grid min-w-0 gap-3">
      <Widget title="Share of your counted time" meta="Past six projects, the smaller ones are put together as Other.">
        {counted.length === 0 ? (
          <EmptyState title="No counted time in this range" />
        ) : (
          <div className="flex flex-col items-center gap-6 sm:flex-row">
            <div
              className="flex-none"
              role="img"
              aria-label={`Counted time by project: ${slices.map((s) => `${s.label} ${duration(s.value)}`).join(", ")}.`}
            >
              <PieChart data={slices} size={220} innerRadius={68} padAngle={0.025}>
                {slices.map((_, i) => (
                  <PieSlice key={i} index={i} />
                ))}
                <PieCenter defaultLabel="Total">
                  {({ label, value }) => (
                    <div className="grid max-w-[120px] justify-items-center text-center">
                      <p className="max-w-full break-words text-[12px] text-dim">{label}</p>
                      <p className="text-[20px] font-semibold tracking-[-.02em] tabular-nums">{duration(value)}</p>
                    </div>
                  )}
                </PieCenter>
              </PieChart>
            </div>
            <ol className="grid w-full min-w-0 gap-2.5">
              {slices.map((s) => (
                <li key={s.label} className="flex items-center gap-2.5 text-[14px]">
                  <i className="size-2.5 flex-none rounded-[3px]" style={{ background: s.color }} />
                  <span className="min-w-0 flex-1 break-words font-semibold">{s.label}</span>
                  <span className="text-[13px] tabular-nums text-dim">{duration(s.value)}</span>
                  <span className="w-10 text-right text-[13px] tabular-nums text-subtle">
                    {Math.round((s.value / sum.counted_s) * 100)}%
                  </span>
                </li>
              ))}
            </ol>
          </div>
        )}
      </Widget>

      <Widget title="Agent runtime by project" meta="Shown on its own. Never added to counted time.">
        <BarList rows={agentRows} empty="No agent runtime in this range." />
      </Widget>

      <Widget title="All projects" meta="Counted time and agent runtime for this range. Pick a time column to sort.">
        <ProjectTable rows={rows} />
      </Widget>
    </div>
  );
}

type SortKey = "counted_s" | "agent_s";

function ProjectTable({ rows }: { rows: ProjectRow[] }) {
  const projectName = useProjectLabel();
  const [sort, setSort] = useState<{ key: SortKey; dir: "asc" | "desc" }>({ key: "counted_s", dir: "desc" });

  const pick = (key: SortKey) =>
    setSort((s) => (s.key === key ? { key, dir: s.dir === "asc" ? "desc" : "asc" } : { key, dir: "desc" }));

  // Rows with no agent figure always sort last.
  const sorted = [...rows].sort((a, b) => {
    const x = a[sort.key];
    const y = b[sort.key];
    if (x === undefined || y === undefined) return Number(x === undefined) - Number(y === undefined);
    const diff = sort.dir === "asc" ? x - y : y - x;
    return diff || a.name.localeCompare(b.name);
  });

  const timeHead = (key: SortKey, label: string) => (
    <SortHeader label={label} dir={sort.key === key ? sort.dir : undefined} onSort={() => pick(key)} />
  );

  return (
    <DataTable caption="Projects, with counted time, agent runtime and main language">
      <thead>
        <tr>
          <th scope="col">Project</th>
          {timeHead("counted_s", "Your counted time")}
          {timeHead("agent_s", "Agent ran")}
          <th scope="col">Main language</th>
        </tr>
      </thead>
      <tbody>
        {sorted.map((r) => (
          <tr key={r.name}>
            <th scope="row">
              {r.name ? (
                <a className="underline underline-offset-4" href={projectHref(r.name)}>
                  {projectName(r.name)}
                </a>
              ) : (
                projectName(r.name)
              )}
            </th>
            <td className="num">{duration(r.counted_s)}</td>
            <td className="num">{r.agent_s === undefined ? "Not reported" : duration(r.agent_s)}</td>
            <td>{r.language || "Not reported"}</td>
          </tr>
        ))}
      </tbody>
    </DataTable>
  );
}

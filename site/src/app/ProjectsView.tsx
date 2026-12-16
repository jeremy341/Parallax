import { useId, useState } from "react";
import { PieCenter } from "@/components/charts/pie-center";
import { PieChart } from "@/components/charts/pie-chart";
import type { PieData } from "@/components/charts/pie-context";
import { PieSlice } from "@/components/charts/pie-slice";
import { colourMap, MAX_SLICES, OTHER_COLOUR, total, totalsBy } from "./analytics";
import { isDemo, projectHref, useLocation, useMe } from "./api";
import { navigateWithinApp } from "./Shell";
import type { ViewProps } from "./AnalyticsFrame";
import { COLOURS, duration } from "./format";
import { BarList } from "./parts";
import type { Entry } from "./types";
import { ArchiveAction, RepositoryLink, useProjectCatalog } from "./project-management";
import { Button } from "./ui/Button";
import { DataTable, SortHeader } from "./ui/DataTable";
import { EmptyState } from "./ui/EmptyState";
import { Widget } from "./ui/Widget";
import { StatTile } from "./ui/StatTile";
import "./projects/projects.css";

/** One project's row. `agent_s` undefined is "not reported", and `language` undefined is "not reported" too. */
interface ProjectRow {
  name: string;
  counted_s: number;
  agent_s?: number;
  language?: string;
  repo_url?: string | null;
  repo_suggested?: boolean;
  archived?: boolean;
}

const projectName = (name: string) => (name === "" ? "No project" : name);

export default function ProjectsView({ data, entries }: ViewProps) {
  const location = useLocation();
  const demo = isDemo(location);
  const { load, retry, setArchived } = useProjectCatalog(!demo);
  const account = useMe(!demo);
  const status = new URL(location, "http://parallax.local").searchParams.get("project_status") === "archived" ? "archived" : "active";
  const [message, setMessage] = useState("");

  const choose = (next: "active" | "archived") => {
    const url = new URL(window.location.href);
    if (next === "active") url.searchParams.delete("project_status");
    else url.searchParams.set("project_status", next);
    window.history.replaceState(null, "", url);
    window.dispatchEvent(new Event("parallax:navigate"));
    setMessage("");
  };

  if (demo && entries !== undefined) return <ProjectsHistory entries={entries} order={totalsBy(data.history ?? [], "project").map((t) => t.name)} />;
  if (demo) {
    const rows = data.projects.map((p) => ({ name: p.name, counted_s: p.seconds, agent_s: p.agent_s }));
    return <Widget title="Sample projects">
      {rows.length ? <ProjectTable rows={rows} /> : <EmptyState title="No sample projects" />}
    </Widget>;
  }

  const archived = status === "archived";
  const rows: ProjectRow[] = load.state === "ready" ? load.data.filter(row => row.archived === archived) : [];
  const unassigned = data.projects.find(p => p.name === "");
  if (!archived && unassigned && load.state === "ready") rows.push({ name: "", counted_s: unassigned.seconds, agent_s: unassigned.agent_s });
  const csrf = account.state === "ready" ? account.data.csrf : undefined;
  return <div className="projects-view grid min-w-0 gap-5">
    {load.state === "ready" && <ProjectStats rows={rows} label={archived ? "Archived projects" : "Active projects"} />}
    <ProjectStatusTabs status={status} onChange={choose} />
    {load.state === "ready" && <ProjectShare rows={rows} />}
    <Widget
    title={archived ? "Archived projects" : "Active projects"}
    meta="Time for the last 30 days. Archiving changes this list only. It doesn't stop tracking or change public visibility."
  >
    {message && <p className="ui-caption" role="status">{message}</p>}
    {load.state === "loading" ? <div className="ui-skeleton mt-2 h-24 rounded-xl" aria-label="Loading projects" aria-busy="true" /> :
      load.state === "signed-out" ? <EmptyState title="Sign in to see your projects" /> :
      load.state !== "ready" ? <div className="grid justify-items-start gap-2">
        <p className="ui-caption" role="alert">Couldn't load the project list.</p><Button onClick={retry}>Try again</Button>
      </div> :
      rows.length ? <ProjectTable key={status} rows={rows} csrf={csrf} onChanged={(name, next) => {
        if (!load.data.some(p => p.name === name)) retry();
        else setArchived(name, next);
        setMessage(next ? `${name} moved to Archived.` : `${name} restored to Active.`);
      }} /> :
      <EmptyState title={archived ? "No archived projects" : "No active projects"} text={archived ? "Projects you archive will appear here." : "Projects appear here when Parallax records them. You can also restore projects from Archived."} />}
    </Widget>
  </div>;
}

function ProjectStats({ rows, label }: { rows: ProjectRow[]; label: string }) {
  const counted = rows.reduce((sum, row) => sum + row.counted_s, 0);
  const agentReported = rows.length > 0 && rows.every((row) => row.agent_s !== undefined);
  const agent = rows.reduce((sum, row) => sum + (row.agent_s ?? 0), 0);
  return <div className="grid grid-cols-2 gap-3 lg:grid-cols-3">
    <StatTile label={label} value={rows.filter((row) => row.name !== "").length.toLocaleString("en-US")} />
    <StatTile label="Counted time" value={duration(counted)} colour={COLOURS.counted} note="For the projects shown" />
    <StatTile label="Agent runtime" value={agentReported ? duration(agent) : "Not reported"} colour={COLOURS.agent} note="Shown separately from counted time" />
  </div>;
}

function ProjectStatusTabs({ status, onChange }: { status: "active" | "archived"; onChange: (next: "active" | "archived") => void }) {
  return (
    <div className="project-status-tabs" role="group" aria-label="Project status">
      {(["active", "archived"] as const).map((value) => (
        <button key={value} type="button" className="project-status-tab" aria-pressed={status === value} onClick={() => onChange(value)}>
          {value === "active" ? "Active projects" : "Archived projects"}
        </button>
      ))}
    </div>
  );
}

function ProjectShare({ rows }: { rows: ProjectRow[] }) {
  const counted = rows.filter((row) => row.counted_s > 0).sort((a, b) => b.counted_s - a.counted_s);
  const countedTotal = counted.reduce((sum, row) => sum + row.counted_s, 0);
  const shown = counted.length > MAX_SLICES ? counted.slice(0, 5) : counted;
  const otherSeconds = counted.slice(shown.length).reduce((sum, row) => sum + row.counted_s, 0);
  const colours = colourMap(shown.map((row) => row.name), rows.map((row) => row.name));
  const slices: PieData[] = shown.map((row) => ({ label: projectName(row.name), value: row.counted_s, color: colours.get(row.name)! }));
  if (otherSeconds > 0) slices.push({ label: "Other", value: otherSeconds, color: OTHER_COLOUR });

  return (
    <Widget title="Counted time by project" meta="Distribution across the projects shown, for the last 30 days.">
      {countedTotal === 0 ? <EmptyState title="No counted time in this list" text="Project activity will appear here after Parallax records time." /> : (
        <div className="project-share-layout">
          <div className="project-share-chart" role="img" aria-label={`Counted time by project: ${slices.map((slice) => `${slice.label} ${duration(slice.value)}`).join(", ")}.`}>
            <PieChart data={slices} size={220} innerRadius={68} padAngle={0.025}>
              {slices.map((_, index) => <PieSlice key={index} index={index} />)}
              <PieCenter defaultLabel="Counted">
                {({ label, value }) => (
                  <div className="grid max-w-[120px] justify-items-center text-center">
                    <p className="max-w-full break-words text-[12px] text-dim">{label}</p>
                    <p className="text-[20px] font-semibold tracking-[-.02em] tabular-nums">{duration(value)}</p>
                  </div>
                )}
              </PieCenter>
            </PieChart>
          </div>
          <ol className="project-share-legend" aria-label="Counted time by project details">
            {slices.map((slice) => (
              <li key={slice.label}>
                <i aria-hidden="true" style={{ background: slice.color }} />
                <span className="project-share-name">{slice.label}</span>
                <span className="project-share-time">{duration(slice.value)}</span>
                <span className="project-share-percent">{Math.round((slice.value / countedTotal) * 100)}%</span>
              </li>
            ))}
          </ol>
        </div>
      )}
    </Widget>
  );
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
    .map((r) => ({ key: r.name, label: projectName(r.name), seconds: r.agent_s ?? 0, color: "var(--hatch-fill)" }));

  return (
    <div className="grid min-w-0 gap-5">
      <ProjectStats rows={rows} label="Projects in range" />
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

function ProjectTable({ rows, csrf, onChanged }: { rows: ProjectRow[]; csrf?: string; onChanged?: (name: string, archived: boolean) => void }) {
  const searchId = useId();
  const [sort, setSort] = useState<{ key: SortKey; dir: "asc" | "desc" }>({ key: "counted_s", dir: "desc" });
  const [query, setQuery] = useState("");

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
  const needle = query.trim().toLocaleLowerCase();
  const visible = needle ? sorted.filter((row) => `${projectName(row.name)} ${row.language ?? ""} ${row.repo_url ?? ""}`.toLocaleLowerCase().includes(needle)) : sorted;

  const timeHead = (key: SortKey, label: string) => (
    <SortHeader label={label} dir={sort.key === key ? sort.dir : undefined} onSort={() => pick(key)} />
  );

  return (
    <>
    <div className="project-table-tools">
      <label className="project-search-label" htmlFor={searchId}>Search projects
        <input id={searchId} className="project-search" type="search" value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Name, language, or repository" aria-describedby={`${searchId}-count`} />
      </label>
      <p className="ui-caption" id={`${searchId}-count`} aria-live="polite">Showing {visible.length} of {rows.length} {rows.length === 1 ? "project" : "projects"}</p>
    </div>
    <p className="project-table-scroll-hint ui-caption">Swipe or scroll horizontally to see all columns.</p>
    <DataTable caption="Projects, with counted time, agent runtime and main language">
      <thead>
        <tr>
          <th scope="col">Project</th>
          {timeHead("counted_s", "Your counted time")}
          {timeHead("agent_s", "Agent ran")}
          <th scope="col">Main language</th>
          {onChanged && <th scope="col">Actions</th>}
        </tr>
      </thead>
      <tbody>
        {visible.length === 0 ? (
          <tr><td className="project-table-no-results" colSpan={onChanged ? 5 : 4}>No projects match “{query.trim()}”.</td></tr>
        ) : visible.map((r) => (
          <tr key={r.name}>
            <th scope="row">
              {r.name ? (
                <div className="grid justify-items-start gap-1 py-1">
                  <a className="underline underline-offset-4 break-words" href={projectHref(r.name)} onClick={navigateWithinApp}>{r.name}</a>
                  <RepositoryLink href={r.repo_url} name={r.name} suggested={r.repo_suggested} />
                </div>
              ) : (
                projectName(r.name)
              )}
            </th>
            <td className="num">{duration(r.counted_s)}</td>
            <td className="num">{r.agent_s === undefined ? "Not reported" : duration(r.agent_s)}</td>
            <td>{r.language || "Not reported"}</td>
            {onChanged && <td>{r.name && csrf && <ArchiveAction name={r.name} archived={!!r.archived} csrf={csrf} onChanged={onChanged} />}</td>}
          </tr>
        ))}
      </tbody>
    </DataTable>
    </>
  );
}

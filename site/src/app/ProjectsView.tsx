// Projects: search and sort, grouped by when each was last worked on. Each row has its weeks, its counted time
// with the split, and when it was last active. Agent runtime is printed beside it and never added.
import { useId, useState } from "react";
import { addDays, fromIso, iso, total, totalsBy, weekStart } from "./analytics";
import { isDemo, projectHref, useLocation, useMe } from "./api";
import { navigateWithinApp } from "./Shell";
import type { ViewProps } from "./AnalyticsFrame";
import { duration, shortDate } from "./format";
import type { Entry } from "./types";
import { Dot, Tags, TimeByTag } from "./ProjectLabels";
import { tagsOf, withTag } from "./project-labels";
import { sampleLabels } from "./sample";
import { ArchiveAction, RepositoryLink, useProjectCatalog } from "./project-management";
import { projectSplits, splitParts, type Split } from "./split";
import { Button } from "./ui/Button";
import { GroupKey, SplitBar } from "./ui/calm";
import { EmptyState } from "./ui/EmptyState";
import { SegmentedControl } from "./ui/SegmentedControl";
import { Widget } from "./ui/Widget";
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
  split?: Split;
  color?: string;
  description?: string;
  tags?: string[];
}

const projectName = (name: string) => (name === "" ? "No project" : name);
const WEEKS = 12;

/** Counted time per week for the last twelve weeks, and the last day with any, from all of the history. */
function activity(history: Entry[], today: string) {
  const starts: string[] = [];
  for (let i = WEEKS - 1; i >= 0; i--) starts.push(weekStart(iso(addDays(fromIso(today), -7 * i))));
  const out = new Map<string, { weeks: number[]; last: string }>();
  for (const e of history) {
    if (e.counted_s <= 0) continue;
    let item = out.get(e.project);
    if (!item) out.set(e.project, (item = { weeks: Array.from({ length: WEEKS }, () => 0), last: e.date }));
    if (e.date > item.last) item.last = e.date;
    const week = starts.indexOf(weekStart(e.date));
    if (week >= 0) item.weeks[week] += e.counted_s;
  }
  return out;
}

export default function ProjectsView({ data, entries, dates, rangeLabel, filters }: ViewProps) {
  const location = useLocation();
  const demo = isDemo(location);
  const { load, retry, setArchived } = useProjectCatalog(!demo);
  const account = useMe(!demo);
  const status = new URL(location, "http://parallax.local").searchParams.get("project_status") === "archived" ? "archived" : "active";
  const [message, setMessage] = useState("");
  const tag = new URL(location, "http://parallax.local").searchParams.get("tag") ?? "";
  const chooseTag = (next: string) => {
    const url = new URL(window.location.href);
    if (next) url.searchParams.set("tag", next);
    else url.searchParams.delete("tag");
    window.history.replaceState(null, "", url);
    window.dispatchEvent(new Event("parallax:navigate"));
  };

  const choose = (next: "active" | "archived") => {
    const url = new URL(window.location.href);
    if (next === "active") url.searchParams.delete("project_status");
    else url.searchParams.set("project_status", next);
    window.history.replaceState(null, "", url);
    window.dispatchEvent(new Event("parallax:navigate"));
    setMessage("");
  };

  const history = data.history ?? [];
  const tagPicker = (all: ProjectRow[]) => {
    const known = tagsOf(all);
    if (tag && !known.includes(tag)) known.push(tag);
    return known.length > 0 && (
      <select className="ui-control" aria-label="Filter by tag" value={tag} onChange={(event) => chooseTag(event.target.value)}>
        <option value="">All tags</option>
        {known.map((t) => <option key={t} value={t}>{t}</option>)}
      </select>
    );
  };
  if (demo) {
    const splits = projectSplits(entries ?? []);
    const rows: ProjectRow[] = entries === undefined
      ? data.projects.map((p) => ({ name: p.name, counted_s: p.seconds, agent_s: p.agent_s }))
      : totalsBy(entries, "project").map((t) => ({ name: t.name, ...sampleLabels(t.name), counted_s: t.counted_s, agent_s: t.agent_s, language: mainLanguage(entries.filter((e) => e.project === t.name)), split: splits.get(t.name) }));
    if (entries !== undefined && total(entries).counted_s === 0 && total(entries).agent_s === 0) {
      return <EmptyState title="Nothing in this range" text="No time matches this range and these filters." />;
    }
    const shown = withTag(rows, tag);
    return (
      <div className="grid min-w-0 gap-3">
        <Widget title="Sample projects" meta={entries === undefined ? "Counted time for the last 30 days." : `Counted time, ${rangeLabel.toLowerCase()}.`} actions={tagPicker(rows)}>
          {shown.length ? <ProjectList rows={shown} history={history} today={data.today.date} /> : <EmptyState title={rows.length ? "No project has this tag" : "No sample projects"} />}
        </Widget>
        <TimeByTag dates={dates} />
      </div>
    );
  }

  const archived = status === "archived";
  // With history, each row's time is the chosen range with the filters applied. A server without it sends
  // only the last 30 days, and then only the project filter can apply.
  const filtered = Object.values(filters).some((values) => values?.length);
  const totals = entries && new Map(totalsBy(entries, "project").map((t) => [t.name, t]));
  const splits = projectSplits(entries ?? []);
  const inRange = (row: ProjectRow): ProjectRow => {
    if (!totals) return row;
    const sum = totals.get(row.name);
    return { ...row, counted_s: sum?.counted_s ?? 0, agent_s: sum?.agent_s ?? 0, split: splits.get(row.name) };
  };
  // Filters narrow the list to the projects they match. The range alone only changes the numbers, so that
  // a project with no time in it can still be opened, archived or restored.
  const matches = (row: ProjectRow) => totals ? !filtered || totals.has(row.name) : !filters.project?.length || filters.project.includes(row.name);
  const catalog: ProjectRow[] = load.state === "ready" ? load.data.filter((row) => row.archived === archived) : [];
  if (!archived && load.state === "ready") {
    const unassigned = data.projects.find((p) => p.name === "");
    if (totals ? totals.has("") : unassigned) catalog.push({ name: "", counted_s: unassigned?.seconds ?? 0, agent_s: unassigned?.agent_s });
  }
  const rows = withTag(catalog, tag).filter(matches).map(inRange);
  const csrf = account.state === "ready" ? account.data.csrf : undefined;

  return (
    <div className="grid min-w-0 gap-3">
    <Widget
      title={archived ? "Archived projects" : "Active projects"}
      meta={`Time for ${entries === undefined ? "the last 30 days" : rangeLabel === "Custom" ? "the chosen dates" : rangeLabel.toLowerCase()}. Archiving changes this list only. It doesn't stop tracking or change public visibility.`}
      actions={<div className="flex flex-wrap items-center gap-2">{tagPicker(load.state === "ready" ? load.data : [])}<SegmentedControl label="Project status" value={status} options={[["active", "Active"], ["archived", "Archived"]] as const} onChange={choose} /></div>}
    >
      {message && <p className="ui-caption mb-2" role="status">{message}</p>}
      {load.state === "loading" ? <div className="ui-skeleton h-24 !bg-card-2" aria-label="Loading projects" aria-busy="true" /> :
        load.state === "signed-out" ? <EmptyState title="Sign in to see your projects" /> :
        load.state !== "ready" ? <div className="grid justify-items-start gap-2">
          <p className="ui-caption" role="alert">Couldn't load the project list.</p><Button onClick={retry}>Try again</Button>
        </div> :
        rows.length ? <ProjectList key={status} rows={rows} history={history} today={data.today.date} csrf={csrf} onChanged={(name, next) => {
          if (!load.data.some((p) => p.name === name)) retry();
          else setArchived(name, next);
          setMessage(next ? `${name} moved to Archived.` : `${name} restored to Active.`);
        }} /> :
        catalog.length ? <EmptyState title="No matching projects" text={tag && !withTag(catalog, tag).length ? `No ${status} project is tagged ${tag}.` : "No project has time that matches this range and these filters."} /> :
        <EmptyState title={archived ? "No archived projects" : "No active projects"} text={archived ? "Projects you archive will appear here." : "Projects appear here when Parallax records them. You can also restore projects from Archived."} />}
    </Widget>
    <TimeByTag dates={dates} />
    </div>
  );
}

/** The language with the most counted time in a project. "" means not reported, so it is skipped. */
function mainLanguage(list: Entry[]): string | undefined {
  const seconds = new Map<string, number>();
  for (const e of list) {
    if (e.language) seconds.set(e.language, (seconds.get(e.language) ?? 0) + e.counted_s);
  }
  return [...seconds].sort((a, b) => b[1] - a[1])[0]?.[0];
}

type Sort = "recent" | "time" | "agent" | "name";
const SORTS = [["recent", "Recent"], ["time", "Most time"], ["agent", "Agent ran"], ["name", "A–Z"]] as const;

function ProjectList({ rows, history, today, csrf, onChanged }: { rows: ProjectRow[]; history: Entry[]; today: string; csrf?: string; onChanged?: (name: string, archived: boolean) => void }) {
  const searchId = useId();
  const known = activity(history, today);
  const dated = known.size > 0;
  const [picked, setPicked] = useState<Sort | null>(null);
  const sort: Sort = picked ?? (dated ? "recent" : "time");
  const [query, setQuery] = useState("");

  const byName = (a: ProjectRow, b: ProjectRow) => a.name.localeCompare(b.name);
  const sorted = [...rows].sort((a, b) => {
    if (sort === "name") return byName(a, b);
    if (sort === "agent") return (b.agent_s ?? -1) - (a.agent_s ?? -1) || byName(a, b);
    if (sort === "recent") return (known.get(b.name)?.last ?? "").localeCompare(known.get(a.name)?.last ?? "") || b.counted_s - a.counted_s || byName(a, b);
    return b.counted_s - a.counted_s || byName(a, b);
  });
  const needle = query.trim().toLocaleLowerCase();
  const visible = needle ? sorted.filter((row) => `${projectName(row.name)} ${row.language ?? ""} ${row.repo_url ?? ""} ${row.description ?? ""} ${(row.tags ?? []).join(" ")}`.toLocaleLowerCase().includes(needle)) : sorted;

  const ago = (days: number) => iso(addDays(fromIso(today), -days));
  const groups: [string, ProjectRow[]][] = sort === "recent"
    ? ([
        ["Last 7 days", visible.filter((r) => (known.get(r.name)?.last ?? "") >= ago(6))],
        ["Last 30 days", visible.filter((r) => { const last = known.get(r.name)?.last ?? ""; return last < ago(6) && last >= ago(29); })],
        ["Earlier", visible.filter((r) => (known.get(r.name)?.last ?? "") < ago(29))],
      ] as [string, ProjectRow[]][]).filter(([, list]) => list.length)
    : [["", visible]];

  return (
    <>
      <div className="project-tools">
        <label className="sr-only" htmlFor={searchId}>Search projects</label>
        <input id={searchId} className="project-search" type="search" value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Name, tag, language or repository" aria-describedby={`${searchId}-count`} />
        <SegmentedControl label="Sort by" value={sort} options={dated ? SORTS : SORTS.slice(1)} onChange={setPicked} />
      </div>
      <p className="sr-only" id={`${searchId}-count`} aria-live="polite">Showing {visible.length} of {rows.length} {rows.length === 1 ? "project" : "projects"}</p>
      {rows.some((r) => r.split) && <GroupKey rows={rows} />}
      {visible.length === 0 && <p className="py-6 text-center text-dim">No projects match “{query.trim()}”.</p>}
      {groups.map(([title, list]) => (
        <section key={title || "all"} aria-label={title || "Projects"}>
          {title && <h3 className="project-group">{title} <span>{list.length}</span></h3>}
          <ul className="project-list">
            {list.map((row) => {
              const seen = known.get(row.name);
              const most = Math.max(...(seen?.weeks ?? [0]), 1);
              return (
                <li key={row.name} className="project-row">
                  <div className="project-what">
                    {row.name
                      ? <a className="project-name hover:underline" href={projectHref(row.name)} onClick={navigateWithinApp}><Dot color={row.color} />{row.name}</a>
                      : <span className="project-name text-dim">{projectName(row.name)}</span>}
                    {row.description && <p className="ui-caption [overflow-wrap:anywhere]">{row.description}</p>}
                    <p className="ui-caption">{row.language ?? (seen ? `Last active ${shortDate(seen.last)}` : "")}</p>
                    <Tags tags={row.tags} />
                    <RepositoryLink href={row.repo_url} name={row.name} suggested={row.repo_suggested} />
                  </div>
                  <span className="project-weeks" role="img" aria-label={seen ? `Counted time over the last ${WEEKS} weeks, ${duration(seen.weeks.reduce((s, w) => s + w, 0))} in all` : "No weekly history"}>
                    {(seen?.weeks ?? []).map((w, i) => <i key={i} data-empty={w <= 0 || undefined} data-now={i === WEEKS - 1 || undefined} style={w > 0 ? { height: `${Math.max(12, (w / most) * 100)}%` } : undefined} />)}
                  </span>
                  <span className="project-total">
                    <b>{duration(row.counted_s)}</b>
                    <SplitBar parts={row.split ? splitParts(row.split) : [{ id: "total", label: "Counted", colour: "var(--series)", seconds: row.counted_s }]} />
                  </span>
                  <span className="project-agent">
                    <b>{row.agent_s === undefined ? "–" : duration(row.agent_s)}</b>
                    <small>{row.agent_s === undefined ? "agent not reported" : "agent ran"}</small>
                  </span>
                  <span className="project-action">
                    {onChanged && row.name && csrf && <ArchiveAction name={row.name} archived={!!row.archived} csrf={csrf} onChanged={onChanged} />}
                  </span>
                </li>
              );
            })}
          </ul>
        </section>
      ))}
    </>
  );
}

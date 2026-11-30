// The page for one project: its totals, the last 30 days, how the time was counted, and recent commits.
// Counted time and agent runtime are shown apart and are never added together.
import { useState } from "react";
import { brandColour } from "./brand";
import { Gate, Shell, navigateWithinApp } from "./Shell";
import { isDemo, navHref, useLocation, useMe, useProject } from "./api";
import { CLASSES, COLOURS, duration, unixDate } from "./format";
import { BarList, type Row } from "./parts";
import { TimeByDay } from "./StackedDays";
import { buttonClass } from "./ui/Button";
import { DataTable } from "./ui/DataTable";
import { EmptyState } from "./ui/EmptyState";
import { Icon } from "./ui/icons";
import { StatTile } from "./ui/StatTile";
import { Widget } from "./ui/Widget";
import { ArchiveAction, RepositoryEditor, RepositoryLink, safeProjectLink } from "./project-management";
import type { Project } from "./types";
import "./projects/projects.css";


export default function ProjectPage() {
  const location = useLocation();
  const name = new URL(location, "http://parallax.local").searchParams.get("name") ?? "";
  const load = useProject(name);
  const account = useMe();
  const demo = isDemo(location);
  const csrf = account.state === "ready" ? account.data.csrf : undefined;

  return (
    <Shell account={account}>
      <Gate load={load}>
        {(p) => {
          const classRows: Row[] = p.classes.map((c) => ({
            key: c.id,
            label: CLASSES[c.id].label,
            seconds: c.seconds,
            color: CLASSES[c.id].color,
            note: CLASSES[c.id].note,
          }));
          const languageRows: Row[] = p.languages.map((l) => ({ key: l.name, label: l.name, seconds: l.seconds, color: brandColour("language", l.name) }));

          return (
            <div className="project-detail grid min-w-0">
              <ProjectHeader key={name + ":" + p.name} project={p} csrf={csrf} demo={demo} location={location} />

              <div className="grid gap-3 sm:grid-cols-3">
                <StatTile label="All time (counted)" value={duration(p.total_counted_s)} colour={COLOURS.counted} />
                <StatTile label="Last 7 days (counted)" value={duration(p.week_counted_s)} colour={COLOURS.counted} note={`Agent ran ${duration(p.week_agent_s)}`} />
                <StatTile label="Commits" value={p.commit_count.toLocaleString("en-US")} />
              </div>

              <Widget title="Last 30 days">
                <TimeByDay days={p.days} />
              </Widget>

              <div className="grid gap-3 lg:grid-cols-2">
                <Widget title="How the time was counted" meta="Counted time for the last 30 days.">
                  <BarList rows={classRows} empty="No counted time in the last 30 days." />
                </Widget>
                <Widget title="Languages" meta="Counted time for the last 30 days.">
                  <BarList rows={languageRows} empty="No editor plugin has reported a language yet." />
                </Widget>
              </div>

              <Widget title="Recent commits" meta="Commits are shown as context. They do not add time to the counted total.">
                {p.commits.length === 0 ? (
                  <EmptyState title="No commits have been recorded for this project yet" />
                ) : (
                  <>
                  <p className="project-table-scroll-hint ui-caption">Swipe or scroll horizontally to view every commit column.</p>
                  <DataTable caption="Recent commits" dense>
                    <thead>
                      <tr>
                        <th scope="col">Commit</th>
                        <th scope="col">Date</th>
                        <th scope="col" className="num">Files</th>
                        <th scope="col" className="num">Added</th>
                        <th scope="col" className="num">Removed</th>
                      </tr>
                    </thead>
                    <tbody>
                      {p.commits.map((c) => {
                        const hashUrl = safeProjectLink(c.url);
                        return (
                          <tr key={`${c.short}-${c.at}`}>
                            <th scope="row" className="whitespace-nowrap font-mono text-[13px]">
                              {hashUrl ? (
                                <a className="underline underline-offset-4" href={hashUrl} rel="noreferrer noopener" target="_blank">
                                  {c.short}
                                </a>
                              ) : (
                                c.short
                              )}
                            </th>
                            <td className="whitespace-nowrap text-dim">{unixDate(c.at)}</td>
                            <td className="num">{c.files.toLocaleString("en-US")}</td>
                            <td className="num">+{c.added}</td>
                            <td className="num">-{c.removed}</td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </DataTable>
                  </>
                )}
              </Widget>
            </div>
          );
        }}
      </Gate>
    </Shell>
  );
}

function ProjectHeader({ project: p, csrf, demo, location }: { project: Project; csrf?: string; demo: boolean; location: string }) {
  const [archived, setArchived] = useState(!!p.archived);
  const [repo, setRepo] = useState({ url: p.repo_url, suggested: p.repo_suggested ?? true });
  const [message, setMessage] = useState("");
  const back = navHref("projects", location) + (archived ? "&project_status=archived" : "");
  return <header className="project-detail-header">
    <a className={buttonClass("ghost", "sm") + " project-detail-back"} href={back} onClick={navigateWithinApp}>
      <Icon name="left" /> Projects
    </a>
    <div className="project-detail-title-row">
      <h1 className="project-detail-title">{p.name}</h1>
      {!demo && csrf && <ArchiveAction name={p.name} archived={archived} csrf={csrf} onChanged={(_, next) => {
        setArchived(next);
        setMessage(next ? "Moved to Archived. Tracking and visibility are unchanged." : "Restored to Active.");
      }} />}
    </div>
    <div className="project-detail-badges">
      <RepositoryLink href={repo.url} name={p.name} suggested={repo.suggested} />
      {archived && <span className="project-detail-badge">Archived</span>}
      {p.hidden && <span className="project-detail-badge">Hidden from your public profile</span>}
    </div>
    <dl className="project-detail-meta">
      <div><dt>First seen</dt><dd>{unixDate(p.first_seen)}</dd></div>
      <div><dt>Last seen</dt><dd>{unixDate(p.last_seen)}</dd></div>
    </dl>
    {!demo && csrf && <RepositoryEditor name={p.name} csrf={csrf} value={repo.url} suggested={repo.suggested} onChanged={(url, suggested) => {
      setRepo({ url, suggested });
      setMessage(url ? "Repository link saved privately." : "Repository link removed from your dashboard.");
    }} />}
    {message && <p className="ui-caption" role="status" aria-live="polite">{message}</p>}
  </header>;
}

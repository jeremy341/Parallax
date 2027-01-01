// The page for one project: its totals, the last 30 days, how the time was counted, and recent commits.
// Counted time and agent runtime are shown apart and are never added together.
import { useState } from "react";
import { Gate, Shell, navigateWithinApp } from "./Shell";
import { isDemo, navHref, replayHref, useLocation, useMe, useProject } from "./api";
import { countedClassDisplay, duration, shortDate, unixDate } from "./format";
import { accountsFor, splitOf, splitParts } from "./split";
import { Facts, PageHead, SeriesList, SplitWithKey } from "./ui/calm";
import { DataTable } from "./ui/DataTable";
import { columnsOf, DayColumns } from "./ui/DayColumns";
import { EmptyState } from "./ui/EmptyState";
import { Icon } from "./ui/icons";
import { Widget } from "./ui/Widget";
import { BadgeSettings } from "./BadgeSettings";
import { Dot, LabelsEditor, Tags } from "./ProjectLabels";
import type { Labels } from "./project-labels";
import { Button } from "./ui/Button";
import { ArchiveAction, RepositoryEditor, RepositoryLink, safeProjectLink } from "./project-management";
import type { Project } from "./types";
import "./projects/projects.css";
import { useWindowDays, WindowLabels } from "./WindowKinds";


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
          const classRows = p.classes.map((c) => ({ key: c.id, value: c.seconds, label: countedClassDisplay(c.id).label }));
          const languageRows = p.languages.map((l) => ({ key: l.name, value: l.seconds, label: l.name, language: l.name }));

          return (
            <div className="project-detail grid min-w-0 gap-3">
              <ProjectHeader key={name + ":" + p.name} project={p} csrf={csrf} demo={demo} location={location} />

              <Widget title="Last 30 days">
                <ProjectDays key={p.name} project={p} location={location} />
              </Widget>

              <div className="two-up">
                <Widget title="How the time was counted" hint="Last 30 days">
                  <SeriesList share rows={classRows} empty="No counted time in the last 30 days." />
                  <ProjectWindowLabels name={p.name} days={p.days} />
                </Widget>
                <Widget title="Languages" hint="Last 30 days">
                  <SeriesList share rows={languageRows} empty="No editor plugin has reported a language yet." />
                </Widget>
              </div>

              {!demo && csrf && !p.hidden && <BadgeSettings key={"badge:" + p.name} project={p.name} csrf={csrf} />}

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

/** The days as columns. Choosing one gives the way into it. */
function ProjectDays({ project: p, location }: { project: Project; location: string }) {
  const [chosen, setChosen] = useState<string>();
  return (
    <>
      <DayColumns columns={columnsOf(p.days)} label="The last 30 days of this project" selected={chosen ?? ""} onSelect={setChosen} />
      <p className="ui-caption" role="status">
        {chosen
          ? <a className="ui-link" href={`${replayHref(chosen, location)}&project=${encodeURIComponent(p.name)}`} onClick={navigateWithinApp}>Open {shortDate(chosen)} in this project</a>
          : "Choose a day to open it."}
      </p>
    </>
  );
}

function ProjectWindowLabels({ name, days }: { name: string; days: Project["days"] }) {
  const windows = useWindowDays(days[0]?.date ?? "", days[days.length - 1]?.date ?? "", name);
  return <WindowLabels days={windows} />;
}

function ProjectHeader({ project: p, csrf, demo, location }: { project: Project; csrf?: string; demo: boolean; location: string }) {
  const [archived, setArchived] = useState(!!p.archived);
  const [repo, setRepo] = useState({ url: p.repo_url, suggested: p.repo_suggested ?? true });
  const [message, setMessage] = useState("");
  const [labels, setLabels] = useState<Labels>({ color: p.color, description: p.description, tags: p.tags });
  const [editing, setEditing] = useState(false);
  const back = navHref("projects", location) + (archived ? "&project_status=archived" : "");
  const month = p.days.reduce((sum, d) => sum + d.counted_s, 0);
  const split = splitOf(p.classes.map((c) => ({ kind: c.id, seconds: c.seconds })));
  return <>
    <a className="project-back w-fit" href={back} onClick={navigateWithinApp}>
      <Icon name="left" /> Projects
    </a>
    <PageHead
      title={<><Dot color={labels.color} />{p.name}</>}
      line={`First seen ${unixDate(p.first_seen)} · last seen ${unixDate(p.last_seen)}`}
      actions={(archived || p.hidden) && <span className="flex flex-wrap gap-2">
        {archived && <span className="project-detail-badge">Archived</span>}
        {p.hidden && <span className="project-detail-badge">Hidden from your public profile</span>}
      </span>}
    >
      {labels.description}
    </PageHead>
    <Tags tags={labels.tags} />
    <section className="hero-card" aria-label="This project">
      <div className="hero-main">
        <p className="hero-label">Counted, last 30 days</p>
        <p className="hero-total">{duration(month)}</p>
        {month > 0 && accountsFor(split, month)
          ? <SplitWithKey label="Counted time by activity, last 30 days" parts={splitParts(split)} />
          : <p className="ui-caption">{month > 0 ? "The split isn’t reported for this time." : "No counted time in the last 30 days."}</p>}
      </div>
      <Facts items={[
        { label: "Last 7 days", value: duration(p.week_counted_s), note: "counted" },
        { label: "Agent runtime", value: duration(p.week_agent_s), note: "last 7 days, not added", striped: true },
        { label: "All time", value: duration(p.total_counted_s), note: "counted" },
        { label: "Commits", value: p.commit_count.toLocaleString("en-US") },
      ]} />
    </section>
    {(repo.url || csrf || message) && <div className="project-detail-tools">
      <RepositoryLink href={repo.url} name={p.name} suggested={repo.suggested} />
      {!demo && csrf && <RepositoryEditor name={p.name} csrf={csrf} value={repo.url} suggested={repo.suggested} onChanged={(url, suggested) => {
        setRepo({ url, suggested });
        setMessage(url ? "Repository link saved privately." : "Repository link removed from your dashboard.");
      }} />}
      {!demo && csrf && <ArchiveAction name={p.name} archived={archived} csrf={csrf} onChanged={(_, next) => {
        setArchived(next);
        setMessage(next ? "Moved to Archived. Tracking and visibility are unchanged." : "Restored to Active.");
      }} />}
      {csrf && !editing && <Button size="sm" variant="ghost" onClick={() => setEditing(true)}>Colour, description and tags</Button>}
      {csrf && editing && <LabelsEditor name={p.name} labels={labels} csrf={csrf} onClose={() => setEditing(false)} onSaved={(next) => {
        setLabels(next);
        setEditing(false);
        setMessage("Saved.");
      }} />}
      {message && <p className="ui-caption" role="status" aria-live="polite">{message}</p>}
    </div>}
  </>;
}

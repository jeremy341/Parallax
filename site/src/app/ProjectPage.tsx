// The page for one project: its totals, the last 30 days, how the time was counted, and recent commits.
// Counted time and agent runtime are shown apart and are never added together.
import { ProjectSettings, type ProjectSettingsData } from "./ProjectSettings";
import { projectLabel } from "./ProjectIdentity";
import { brandColour } from "./brand";
import { useState } from "react";
import { Gate, Shell } from "./Shell";
import { dashboardHref, useProject } from "./api";
import { CLASSES, COLOURS, duration, unixDate } from "./format";
import { BarList, type Row } from "./parts";
import { TimeByDay } from "./StackedDays";
import { buttonClass } from "./ui/Button";
import { DataTable } from "./ui/DataTable";
import { EmptyState } from "./ui/EmptyState";
import { Icon } from "./ui/icons";
import { StatTile } from "./ui/StatTile";
import { Widget } from "./ui/Widget";
import { BucketSummary } from "./BucketSummary";

const isHttps = (url: unknown): url is string => typeof url === "string" && url.startsWith("https://");

export default function ProjectPage() {
  const [name] = useState(() => new URLSearchParams(window.location.search).get("name") ?? "");
  const load = useProject(name);
  const [preferences, setPreferences] = useState<ProjectSettingsData | null>(null);

  return (
    <Shell>
      <Gate load={load}>
        {(p) => {
          const savedRepo = preferences ? preferences.repo_url : p.repo_url;
          const repoUrl = isHttps(savedRepo) ? savedRepo : null;
          const classRows: Row[] = p.classes.map((c) => ({
            key: c.id,
            label: CLASSES[c.id].label,
            seconds: c.seconds,
            color: CLASSES[c.id].color,
            note: CLASSES[c.id].note,
          }));
          const languageRows: Row[] = p.languages.map((l) => ({ key: l.name, label: l.name, seconds: l.seconds, color: brandColour("language", l.name) }));

          return (
            <div className="grid min-w-0 gap-3">
              <div className="grid min-w-0 justify-items-start gap-2">
                <a className={`${buttonClass("ghost", "sm")} -ml-2.5`} href={dashboardHref()}>
                  <Icon name="left" />
                  Dashboard
                </a>
                <h1 className="ui-page-title max-w-full">{(preferences ? preferences.display_name : p.display_name) || projectLabel(p.name)}</h1>
                <div className="ui-caption flex flex-wrap items-center gap-x-4 gap-y-1">
                  {repoUrl && (
                    <a className="underline underline-offset-4 hover:text-ink" href={repoUrl} rel="noreferrer noopener" target="_blank">
                      Repository
                    </a>
                  )}
                  {(preferences?.hidden ?? p.hidden) && <span>Hidden from your public profile</span>}
                  <a className="underline underline-offset-4" href={`/app/evidence/?project=${encodeURIComponent(p.name)}`}>Preview evidence for this project</a>
                  <span>First seen {unixDate(p.first_seen)} · Last seen {unixDate(p.last_seen)}</span>
                </div>
              </div>

              <ProjectSettings project={p.name} onSaved={setPreferences} />

              <div className="grid gap-3 sm:grid-cols-3">
                <StatTile label="All time (counted)" value={duration(p.total_counted_s)} colour={COLOURS.counted} />
                <StatTile label="Last 7 days (counted)" value={duration(p.week_counted_s)} colour={COLOURS.counted} note={`Agent ran ${duration(p.week_agent_s)}`} />
                <StatTile label="Commits" value={p.commit_count.toLocaleString("en-US")} />
              </div>

              {p.buckets && <Widget title="Recorded time in this range"><BucketSummary buckets={p.buckets} /></Widget>}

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
                        const hashUrl = isHttps(c.url) ? c.url : null;
                        return (
                          <tr key={`${c.short}-${c.at}`}>
                            <th scope="row" className="font-mono text-[13px]">
                              {hashUrl ? (
                                <a className="underline underline-offset-4" href={hashUrl} rel="noreferrer noopener" target="_blank">
                                  {c.short}
                                </a>
                              ) : (
                                c.short
                              )}
                            </th>
                            <td className="text-dim">{unixDate(c.at)}</td>
                            <td className="num">{c.files.toLocaleString("en-US")}</td>
                            <td className="num">+{c.added}</td>
                            <td className="num">-{c.removed}</td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </DataTable>
                )}
              </Widget>
            </div>
          );
        }}
      </Gate>
    </Shell>
  );
}

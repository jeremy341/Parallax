// Languages and tools: where counted time went, by language, editor, system and kind of counted time.
// Every share here is of counted time only. Agent runtime is never added to a row.
import type { ReactNode } from "react";
import type { ViewProps } from "./AnalyticsFrame";
import { totalsBy, type Total } from "./analytics";
import { countedClassDisplay, duration, osName } from "./format";
import { SeriesList } from "./ui/calm";
import { EmptyState } from "./ui/EmptyState";
import { StatTile } from "./ui/StatTile";
import { Widget } from "./ui/Widget";
import { useWindowDays, WindowLabels } from "./WindowKinds";

const unnamed = (name: string) => (name === "" ? "Not reported" : name);
const systemName = (os: string) => (os === "" ? "Not reported" : osName(os));
const kindName = (id: string) => countedClassDisplay(id).label;

/** The name with the most counted time. A blank name means not reported, so it can't be the top one. */
function TopTile({ title, totals, label }: { title: string; totals: Total[]; label: (name: string) => string }) {
  const top = totals.find((t) => t.name !== "" && t.counted_s > 0);
  return <StatTile label={title} value={top ? label(top.name) : "None"} note={top ? `${duration(top.counted_s)} counted` : "None reported with counted time"} />;
}

const rowsOf = (totals: Total[], label: (name: string) => string, languages = false) =>
  totals.filter((t) => t.counted_s > 0).map((t) => ({ key: t.name, label: label(t.name), value: t.counted_s, language: languages ? t.name : undefined }));

function Panel({ title, totals, label, languages, children }: { title: string; totals: Total[]; label: (name: string) => string; languages?: boolean; children?: ReactNode }) {
  const rows = rowsOf(totals, label, languages);
  return (
    <Widget title={title}>
      {rows.length ? <SeriesList share rows={rows} empty="" /> : <EmptyState title="Nothing in this range" text="No counted time matches this range and these filters." />}
      {children}
    </Widget>
  );
}

export default function ToolsView({ data, entries, dates, filters }: ViewProps) {
  // The finer labels can be asked for one project or all, so they are left out where other filters narrow the list.
  // Without history, the list is the last 30 days of everything.
  const narrowed = !!entries && (!!filters.language?.length || !!filters.editor?.length || !!filters.os?.length
    || (filters.project?.length ?? 0) > 1 || filters.project?.[0] === "");
  const asked = entries ? dates : data.days.slice(-30).map((d) => d.date);
  const windows = useWindowDays(narrowed ? "" : (asked[0] ?? ""), asked[asked.length - 1] ?? "", entries ? filters.project?.[0] : undefined);
  if (!entries) {
    // The dashboard summary still includes 30-day language, project, and activity-class totals.
    const selectedLanguages = filters.language?.length
      ? data.languages.filter((language) => filters.language!.includes(language.name))
      : data.languages;
    const projectTotals: Total[] = data.projects.map((project) => ({ name: project.name, counted_s: project.seconds, agent_s: 0 }));
    const languageTotals: Total[] = data.languages.map((language) => ({ name: language.name, counted_s: language.seconds, agent_s: 0 }));
    return (
      <div className="grid min-w-0 gap-3">
        <div className="grid grid-cols-2 gap-3 xl:grid-cols-4">
          <TopTile title="Top project" totals={projectTotals} label={unnamed} />
          <TopTile title="Top language" totals={languageTotals} label={unnamed} />
          <StatTile label="Languages reported" value={String(data.languages.filter((language) => language.name !== "").length)} note="In the last 30 days" />
          <StatTile label="Counted work types" value={String(data.classes.length)} note="In the last 30 days" />
        </div>
        <div className="two-up">
          <Widget title="Languages" meta="Last 30 days, across all projects. Use the language filter to narrow this list.">
            <SeriesList
              share
              rows={selectedLanguages.map((l) => ({ key: l.name, label: unnamed(l.name), value: l.seconds, language: l.name }))}
              empty={filters.language?.length ? "No language in this selection has time in the last 30 days." : "No editor plugin reported a language in the last 30 days."}
            />
          </Widget>
          <Widget title="Kinds of counted time" meta="Last 30 days, across all projects.">
            <SeriesList share rows={data.classes.map((item) => ({ key: item.id, label: kindName(item.id), value: item.seconds }))} empty="No counted time by work type in the last 30 days." />
            <WindowLabels days={windows} />
          </Widget>
          <Widget title="Editors">
            <EmptyState title="Editor totals need more detail" text="This view will show counted time by editor when the activity timeline includes editor names." />
          </Widget>
          <Widget title="Operating systems">
            <EmptyState title="System totals need more detail" text="This view will show counted time by system when activity can be matched to the device in use." />
          </Widget>
        </div>
      </div>
    );
  }

  return (
    <div className="grid min-w-0 gap-3">
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <TopTile title="Top project" totals={totalsBy(entries, "project")} label={unnamed} />
        <TopTile title="Top language" totals={totalsBy(entries, "language")} label={unnamed} />
        <TopTile title="Top editor" totals={totalsBy(entries, "editor")} label={unnamed} />
        <TopTile title="Top system" totals={totalsBy(entries, "os")} label={systemName} />
      </div>
      <p className="ui-caption">Shares of your counted time. Agent runtime isn't split by language or editor.</p>
      <div className="two-up">
        <Panel title="Languages" languages totals={totalsBy(entries, "language")} label={unnamed} />
        <Panel title="Editors" totals={totalsBy(entries, "editor")} label={unnamed} />
        <Panel title="Operating systems" totals={totalsBy(entries, "os")} label={systemName} />
        <Panel title="Kinds of counted time" totals={totalsBy(entries, "kind")} label={kindName}>
          <WindowLabels days={windows} />
        </Panel>
      </div>
    </div>
  );
}

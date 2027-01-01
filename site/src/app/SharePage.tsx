// The page behind a project's share link, /share/?p=<token>. No sign-in, and nothing about whose project it is.
import { ActivityCalendar } from "./ActivityCalendar";
import { useLoad } from "./api";
import { duration, shortDate } from "./format";
import { PublicShell } from "./PublicShell";
import { sampleSharedProject } from "./sample";
import { Gate } from "./Shell";
import type { SharedProject } from "./sharing";
import type { Entry } from "./types";
import { Facts, SeriesList } from "./ui/calm";
import { Widget } from "./ui/Widget";

export default function SharePage() {
  const token = typeof window === "undefined" ? "" : new URLSearchParams(window.location.search).get("p") ?? "";
  const load = useLoad<SharedProject>(`/api/app/share?p=${encodeURIComponent(token)}`, sampleSharedProject);
  return (
    <PublicShell title={load.state === "ready" ? load.data.name : "Shared project"} banner="Shared project">
      {load.state === "missing" ? <p className="ui-widget">This link doesn't work.</p> : <Gate load={load}>{(project) => <View project={project} />}</Gate>}
    </PublicShell>
  );
}

function View({ project: p }: { project: SharedProject }) {
  const history: Entry[] = p.days.map((d) => ({ date: d.date, counted_s: d.counted_s, hour: 0, project: "", language: "", editor: "", os: "", kind: "other", agent_s: 0 }));
  return (
    <div className="grid min-w-0 gap-3">
      <section className="hero-card" aria-label="Counted time">
        <div className="hero-main">
          <p className="hero-label">Counted time, all of it</p>
          <p className="hero-total !mb-0">{duration(p.counted_s)}</p>
        </div>
        <Facts items={[p.last_active ? { label: "Last active", value: `${shortDate(p.last_active)}, ${p.last_active.slice(0, 4)}` } : { label: "Last active", value: "Not yet", missing: true }]} />
      </section>
      <Widget title="The last year" meta="Counted time by day.">
        <ActivityCalendar history={history} today={p.to} />
      </Widget>
      {p.languages.length > 0 && (
        <Widget title="Languages" meta="Counted time in the last year.">
          <SeriesList rows={p.languages.map((l) => ({ key: l.name, label: l.name, value: l.seconds, language: l.name }))} empty="" />
        </Widget>
      )}
    </div>
  );
}

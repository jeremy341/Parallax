// The public page for one project on a profile: when it was seen, the last 30 days, how the time was counted, and languages.
// Counted time and agent runtime are shown apart and are never added together.
import { isDemo, useLoad, type Load } from "./api";
import { countedClassDisplay, unixDate } from "./format";
import { SeriesList } from "./ui/calm";
import { columnsOf, DayColumns } from "./ui/DayColumns";
import { PublicShell } from "./PublicShell";
import { sampleProfileProject, type PublicProfileProject } from "./profileSample";
import { Gate } from "./Shell";
import { EmptyState } from "./ui/EmptyState";
import { Widget } from "./ui/Widget";

/** The username in a /@username/... address, decoded and without the @. "" when there is none. */
function usernameFromPath(pathname: string): string {
  const match = /\/@([^/]+)/.exec(pathname);
  if (!match) return "";
  try {
    return decodeURIComponent(match[1]);
  } catch {
    return "";
  }
}

/** The project name after /p/ in the address, decoded. "" when there is none. */
function projectNameFromPath(pathname: string): string {
  const at = pathname.indexOf("/p/");
  if (at === -1) return "";
  try {
    return decodeURIComponent(pathname.slice(at + 3).replace(/\/+$/, ""));
  } catch {
    return "";
  }
}

const profilePath = (username: string) => `/@${encodeURIComponent(username)}`;

export default function ProfileProjectPage() {
  const pathname = typeof window === "undefined" ? "" : window.location.pathname;
  const demo = isDemo();
  const username = usernameFromPath(pathname) || (demo ? "sample" : "");
  const name = projectNameFromPath(pathname) || (demo ? "sample/game-port" : "");
  const load = usePublicProfileProject(username, name);
  const title = load.state === "ready" ? load.data.name : name || "Project";
  return (
    <PublicShell title={title}>
      <Gate load={load}>{(project) => <ProjectView project={project} username={username} />}</Gate>
    </PublicShell>
  );
}

function usePublicProfileProject(username: string, name: string): Load<PublicProfileProject> {
  const ready = username !== "" && name !== "";
  const load = useLoad<PublicProfileProject>(
    `/api/app/profile/project?username=${encodeURIComponent(username)}&name=${encodeURIComponent(name)}`,
    () => sampleProfileProject(name),
    ready,
  );
  return ready ? load : { state: "missing" };
}

function ProjectView({ project, username }: { project: PublicProfileProject; username: string }) {
  const demo = isDemo();
  const hasDays = project.days.some((d) => d.counted_s > 0 || d.agent_s > 0);
  const kinds = project.classes
    .filter((c) => c.seconds > 0)
    .map((c) => ({ key: c.id, value: c.seconds, label: countedClassDisplay(c.id).label }));
  const languages = project.languages
    .filter((l) => l.name !== "" && l.seconds > 0)
    .map((l) => ({ key: l.name, label: l.name, value: l.seconds, language: l.name }));

  return (
    <div className="grid min-w-0 gap-3">
      {demo && <p className="ui-caption !text-subtle">Sample data. Nothing on this page was tracked.</p>}
      <div className="flex min-w-0 flex-wrap items-center justify-between gap-3">
        <a className="ui-caption underline underline-offset-4 hover:text-ink" href={profilePath(username)}>
          Back to profile
        </a>
      </div>
      <dl className="grid grid-cols-2 gap-3 sm:max-w-md">
        <div className="min-w-0">
          <dt className="ui-caption">First seen</dt>
          <dd className="font-semibold">{unixDate(project.first_seen)}</dd>
        </div>
        <div className="min-w-0">
          <dt className="ui-caption">Last seen</dt>
          <dd className="font-semibold">{unixDate(project.last_seen)}</dd>
        </div>
      </dl>

      <Widget title="Last 30 days" meta="Counted time and agent runtime, side by side. They are never added together.">
        {hasDays ? (
          <DayColumns columns={columnsOf(project.days)} label="The last 30 days of this project" />
        ) : (
          <EmptyState title="No time in the last 30 days" text="Days with counted time or agent runtime will show here." />
        )}
      </Widget>

      <div className="grid gap-3 lg:grid-cols-2">
        <Widget title="Kinds of counted time" meta="How counted time was recorded, for the last 30 days.">
          {kinds.length > 0 ? <SeriesList share rows={kinds} empty="" /> : <EmptyState title="No counted time in the last 30 days" />}
        </Widget>
        <Widget title="Languages" meta="Counted time for the last 30 days.">
          {languages.length > 0 ? (
            <SeriesList rows={languages} empty="" />
          ) : (
            <EmptyState title="No languages yet" text="Languages appear once an editor plugin reports them." />
          )}
        </Widget>
      </div>
    </div>
  );
}

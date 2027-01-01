// The public profile at /@username: today, the week, the last 30 days, projects, languages and how the time was counted.
// Counted time and agent runtime are shown apart and are never added together.
import { isDemo, useLoad, type Load } from "./api";
import { COLOURS, countedClassDisplay, duration } from "./format";
import { Facts, SeriesList } from "./ui/calm";
import { columnsOf, DayColumns } from "./ui/DayColumns";
import { profileHandle, profileName } from "./profileDisplay";
import { PublicShell } from "./PublicShell";
import { sampleProfile, type PublicProfile } from "./profileSample";
import { Gate } from "./Shell";
import { EmptyState } from "./ui/EmptyState";
import { Widget } from "./ui/Widget";

/** The username in a /@username address, decoded and without the @. "" when there is none. */
function usernameFromPath(pathname: string): string {
  const match = /^\/@([^/]+)\/?$/.exec(pathname);
  if (!match) return "";
  try {
    return decodeURIComponent(match[1]);
  } catch {
    return "";
  }
}

export default function PublicProfilePage() {
  const pathname = typeof window === "undefined" ? "" : window.location.pathname;
  const demo = isDemo();
  const username = usernameFromPath(pathname) || (demo ? "sample" : "");
  const load = usePublicProfile(username);
  const title = load.state === "ready" ? profileName(load.data) : username ? profileHandle(username) : "Profile";
  return (
    <PublicShell title={title}>
      <Gate load={load}>{(profile) => <ProfileView profile={profile} />}</Gate>
    </PublicShell>
  );
}

function usePublicProfile(username: string): Load<PublicProfile> {
  const ready = username !== "";
  const load = useLoad<PublicProfile>(
    `/api/app/profile?username=${encodeURIComponent(username)}`,
    () => sampleProfile(username),
    ready,
  );
  return ready ? load : { state: "missing" };
}

function ProfileView({ profile }: { profile: PublicProfile }) {
  const demo = isDemo();
  const hasDays = profile.days.some((d) => d.counted_s > 0 || d.agent_s > 0);
  const projects = profile.projects
    .filter((p) => p.seconds > 0)
    .map((p) => ({ key: p.name, label: p.name === "" ? "No project" : p.name, value: p.seconds }));
  const kinds = profile.classes
    .filter((c) => c.seconds > 0)
    .map((c) => ({ key: c.id, value: c.seconds, label: countedClassDisplay(c.id).label }));
  const languages = profile.languages
    .filter((l) => l.name !== "" && l.seconds > 0)
    .map((l) => ({ key: l.name, label: l.name, value: l.seconds, language: l.name }));

  return (
    <div className="grid min-w-0 gap-3">
      {demo && <p className="ui-caption !text-subtle">Sample data. Nothing on this page was tracked.</p>}
      <header className="min-w-0">
        <p className="ui-caption">{profileHandle(profile.username)} · public profile</p>
      </header>

      <section className="hero-card" aria-label="Counted this week">
        <div className="hero-main">
          <p className="hero-label">Counted this week</p>
          <p className="hero-total !mb-0">{duration(profile.week.counted_s)}</p>
        </div>
        <Facts
          items={[
            { label: "Today", value: duration(profile.today.counted_s) },
            { label: "Days in a row", value: `${profile.streak_days} ${profile.streak_days === 1 ? "day" : "days"}` },
            { label: "All time", value: duration(profile.all_time_counted_s) },
          ]}
        />
      </section>

      <Widget title="Last 30 days" meta="Counted time and agent runtime, side by side. They are never added together.">
        {hasDays ? (
          <DayColumns columns={columnsOf(profile.days)} label="The last 30 days" />
        ) : (
          <EmptyState title="Nothing counted in the last 30 days" />
        )}
      </Widget>

      <div className="two-up">
        <Widget title="Projects" meta="Last 30 days, counted time only.">
          <SeriesList rows={projects} empty="No projects in the last 30 days." />
        </Widget>
        <Widget title="Languages" meta="Last 30 days, counted time only.">
          <SeriesList rows={languages} empty="No languages reported." />
        </Widget>
      </div>

      <Widget title="Kinds of counted time" meta="How the counted time was made up.">
        <SeriesList share rows={kinds} empty="No counted time in the last 30 days." />
      </Widget>
    </div>
  );
}

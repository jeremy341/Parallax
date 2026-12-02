// The public profile at /@username: today, the week, the last 30 days, projects, languages and how the time was counted.
// Counted time and agent runtime are shown apart and are never added together.
import { brandColour } from "./brand";
import { isDemo, useLoad, type Load } from "./api";
import { COLOURS, countedClassDisplay, duration } from "./format";
import { BarList, DaysChart, type Row } from "./parts";
import { profileHandle, profileName } from "./profileDisplay";
import { PublicShell } from "./PublicShell";
import { sampleProfile, type PublicProfile } from "./profileSample";
import { Gate } from "./Shell";
import { EmptyState } from "./ui/EmptyState";
import { StatTile } from "./ui/StatTile";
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
  const projects: Row[] = profile.projects
    .filter((p) => p.seconds > 0)
    .map((p) => ({ key: p.name, label: p.name === "" ? "No project" : p.name, seconds: p.seconds, color: COLOURS.counted }));
  const kinds: Row[] = profile.classes
    .filter((c) => c.seconds > 0)
    .map((c) => ({ key: c.id, seconds: c.seconds, ...countedClassDisplay(c.id) }));
  const languages: Row[] = profile.languages
    .filter((l) => l.name !== "" && l.seconds > 0)
    .map((l) => ({ key: l.name, label: l.name, seconds: l.seconds, color: brandColour("language", l.name) }));

  return (
    <div className="grid min-w-0 gap-5">
      {demo && <p className="ui-caption !text-subtle">Sample data. Nothing on this page was tracked.</p>}
      <header className="min-w-0">
        <p className="ui-caption">{profileHandle(profile.username)} · public profile</p>
      </header>

      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <StatTile label="Counted today" value={duration(profile.today.counted_s)} colour={COLOURS.counted} />
        <StatTile label="Counted this week" value={duration(profile.week.counted_s)} colour={COLOURS.counted} />
        <StatTile label="Streak" value={`${profile.streak_days} ${profile.streak_days === 1 ? "day" : "days"}`} />
        <StatTile label="All-time counted" value={duration(profile.all_time_counted_s)} colour={COLOURS.counted} />
      </div>

      <Widget title="Last 30 days" meta="Counted time and agent runtime, side by side. They are never added together.">
        {hasDays ? (
          <DaysChart days={profile.days} />
        ) : (
          <EmptyState title="Nothing counted in the last 30 days" />
        )}
      </Widget>

      <div className="grid min-w-0 gap-3 lg:grid-cols-2">
        <Widget title="Projects" meta="Last 30 days, counted time only.">
          <BarList rows={projects} empty="No projects in the last 30 days." />
        </Widget>
        <Widget title="Languages" meta="Last 30 days, counted time only.">
          <BarList rows={languages} empty="No languages reported." />
        </Widget>
      </div>

      <Widget title="Kinds of counted time" meta="How the counted time was made up.">
        <BarList rows={kinds} empty="No counted time in the last 30 days." />
      </Widget>
    </div>
  );
}

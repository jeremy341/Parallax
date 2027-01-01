// Public-profile demos reuse the dashboard sample so their example totals stay consistent.
import { sampleDashboard, sampleProject } from "./sample";
import type { ProfileLink, Sharing } from "./sharing";
import type { ClassTotal, DayTotal, NamedTotal, ProjectTotal } from "./types";

/** GET /api/app/profile?username=. Only what the owner has made public. 404 when there is no public profile. */
export interface PublicProfile {
  username: string;
  display_name: string | null;
  generated_at: number; // unix seconds
  today: DayTotal;
  week: { counted_s: number; agent_s: number }; // the last 7 days including today
  all_time_counted_s: number;
  /** Null when the owner doesn't show it. */
  streak_days: number | null;
  /** What visitors get. The owner is sent the figures anyway. Absent from an older server. */
  shows?: Omit<Sharing, "links">;
  links?: ProfileLink[];
  ai_tools?: { id: string; name: string; prompts: number }[];
  days: DayTotal[]; // exactly 30 entries, oldest first, today last
  projects: ProjectTotal[]; // last 30 days, counted, largest first
  classes: ClassTotal[]; // last 30 days, counted, largest first
  languages: NamedTotal[]; // last 30 days, largest first
}

/** GET /api/app/profile/project?username=&name=. */
export interface PublicProfileProject {
  name: string;
  first_seen: number; // unix seconds
  last_seen: number; // unix seconds
  days: DayTotal[]; // exactly 30 entries, oldest first, today last
  classes: ClassTotal[];
  languages: NamedTotal[];
}

export function sampleProfile(username: string): PublicProfile {
  const dashboard = sampleDashboard();
  return {
    username,
    display_name: null,
    generated_at: dashboard.generated_at,
    today: dashboard.today,
    week: dashboard.week,
    all_time_counted_s: dashboard.all_time_counted_s,
    streak_days: dashboard.streak_days,
    shows: { projects: true, languages: true, activity: true, streak: true, ai_tools: false },
    links: [{ label: "", url: "https://example.com/me", host: "example.com" }],
    days: dashboard.days,
    projects: dashboard.projects,
    classes: dashboard.classes,
    languages: dashboard.languages,
  };
}

export function sampleProfileProject(name: string): PublicProfileProject {
  const project = sampleProject(name);
  return {
    name: project.name,
    first_seen: project.first_seen,
    last_seen: project.last_seen,
    days: project.days,
    classes: project.classes,
    languages: project.languages,
  };
}

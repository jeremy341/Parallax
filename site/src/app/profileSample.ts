// Sample data for ?demo=1 on the public profile pages. It reuses the dashboard's made-up numbers.
// Never shown without the sample banner on the page.
import { sampleDashboard, sampleProject } from "./sample";
import type { ClassTotal, DayTotal, NamedTotal, ProjectTotal } from "./types";

/** GET /api/app/profile?username=. Only what the owner has made public. 404 when there is no public profile. */
export interface PublicProfile {
  username: string;
  display_name: string | null;
  generated_at: number; // unix seconds
  today: DayTotal;
  week: { counted_s: number; agent_s: number }; // the last 7 days including today
  all_time_counted_s: number;
  streak_days: number;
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

// A month or year from GET /api/app/recap, how it is named, and what may go on a picture of it.
import { duration, shortDate } from "./format.ts";

export interface Recap {
  kind: "month" | "year";
  from: string;
  to: string;
  today: string;
  timezone: string;
  running: boolean;
  days: { date: string; counted_s: number }[];
  counted_s: number;
  active_days: number;
  best_day: { date: string; counted_s: number } | null;
  longest_streak_days: number;
  projects: { project: string; counted_s: number }[];
  project_count: number;
  new_projects: number;
  languages: { name: string; seconds: number }[];
  kinds: { kind: string; seconds: number }[];
  ai_tools: { id: string; name: string; prompts: number }[];
  prompts: number;
  commits: number;
  weekday_seconds: number[];
  hour_seconds: number[];
  month_seconds: number[] | null;
  busiest_weekday: { weekday: number; counted_s: number } | null;
  busiest_hour: { hour: number; counted_s: number } | null;
  previous: { from: string; to: string; counted_s: number; active_days: number; change_s: number } | null;
}

export const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"] as const;
const MONTH_NAMES = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
export const WEEKDAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"] as const;

export const periodTitle = (recap: Pick<Recap, "kind" | "from">) =>
  recap.kind === "year" ? recap.from.slice(0, 4) : `${MONTH_NAMES[Number(recap.from.slice(5, 7)) - 1]} ${recap.from.slice(0, 4)}`;

/** The month or year `step` periods away from the one starting at `from`, as the address writes it. */
export function periodQuery(kind: Recap["kind"], from: string, step: number): string {
  const [y, m] = from.split("-").map(Number);
  if (kind === "year") return `year=${y + step}`;
  const d = new Date(y, m - 1 + step, 1);
  return `month=${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

/** One column per day of a month, or per month of a year. */
export const bars = (recap: Recap) =>
  recap.month_seconds
    ? recap.month_seconds.map((counted_s, i) => ({ key: String(i), label: MONTHS[i], counted_s }))
    : recap.days.map((d) => ({ key: d.date, label: shortDate(d.date), counted_s: d.counted_s }));

/** The picture's columns: all of a month, so that a month which has only begun is not one wide bar. */
export function pictureColumns(recap: Recap): { key: string; label: string; counted_s: number }[] {
  const columns = bars(recap);
  if (recap.month_seconds) return columns;
  const rest = Array.from({ length: Math.max(0, Number(recap.to.slice(8)) - columns.length) }, (_, i) => {
    const day = String(columns.length + i + 1).padStart(2, "0");
    return { key: `${recap.from.slice(0, 8)}${day}`, label: "", counted_s: 0 };
  });
  return [...columns, ...rest];
}

/** What is written under the picture's columns: every month of a year, every seventh day of a month. */
export const columnLabels = (columns: { key: string; label: string }[], year: boolean) =>
  columns.map((b, i) => (year ? b.label : i % 7 === 0 ? String(Number(b.key.slice(8))) : ""));

/** The part of /api/app/settings that says which projects are hidden from others. */
export interface Hiding { profile: { hide_projects: boolean }; projects: { id: string; hidden: boolean; merged: string[] }[] }

/**
 * The project names that may go on a picture: none when the person hides all projects or when what is hidden is not
 * known, and never a hidden one.
 */
export function namesForPicture(projects: Recap["projects"], hiding: Hiding | null): Recap["projects"] {
  if (!hiding || hiding.profile.hide_projects) return [];
  const hidden = new Set(hiding.projects.filter((p) => p.hidden).flatMap((p) => [p.id, ...p.merged]));
  return projects.filter((p) => !hidden.has(p.project));
}

export const pictureFacts = (recap: Recap): [string, string][] => [
  ["Active days", String(recap.active_days)],
  ["Best day", recap.best_day ? `${shortDate(recap.best_day.date)}, ${duration(recap.best_day.counted_s)}` : "None"],
  ["Longest streak", recap.longest_streak_days === 1 ? "1 day" : `${recap.longest_streak_days} days`],
  ["Commits", recap.commits.toLocaleString("en-US")],
];

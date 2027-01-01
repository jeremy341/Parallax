import { FILTERS } from "./analytics";
import { here, navHref, type NavId } from "./api";

export const INSIGHT_VIEWS = [
  ["trends", "Trends"],
  ["habits", "Habits"],
  ["tools", "Languages & tools"],
  ["prompts", "Prompts"],
  ["ai", "AI usage"],
] as const;
export type InsightView = (typeof INSIGHT_VIEWS)[number][0];

export const SIDEBAR = [
  ["today", "Today", "today"],
  ["week", "Week", "habits"],
  ["insights", "Insights", "trends"],
  ["projects", "Projects", "projects"],
  ["computers", "Computers", "computers"],
  ["leaderboard", "Leaderboard", "leaderboard"],
] as const;
type SidebarId = (typeof SIDEBAR)[number][0];

const queryKeys = new Set(["view", "demo", "range", "from", "to", ...FILTERS.map(([key]) => key)]);

export function isInsight(view: NavId): view is InsightView {
  return INSIGHT_VIEWS.some(([id]) => id === view);
}

export function sidebarSection(location: string): SidebarId {
  const view = here(location);
  return isInsight(view) ? "insights" : view;
}

/** Keep the existing view URLs and carry the current range, repeated filters and sample across Insights. */
export function insightHref(view: InsightView, location: string): string {
  const params = new URL(location, "http://parallax.local").searchParams;
  for (const key of new Set(params.keys())) {
    if (!queryKeys.has(key)) params.delete(key);
  }
  params.set("view", view);
  return `/app/?${params}`;
}

export function sidebarHref(id: SidebarId, location: string): string {
  if (id === "insights") {
    return isInsight(here(location)) ? insightHref("trends", location) : navHref("trends", location);
  }
  if (id === "projects" && /^\/app\/\?/.test(location) && here(location) === "projects") return location;
  return navHref(id, location);
}

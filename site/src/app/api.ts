import { useEffect, useState } from "react";
import type { Dashboard, Me, Project, Prompts } from "./types";
import { sampleDashboard, sampleMe, sampleProject, samplePrompts } from "./sample";

/** `?demo=1` shows sample data, clearly labelled. Without it, only the real server is used. */
export const isDemo = () => typeof window !== "undefined" && new URLSearchParams(window.location.search).has("demo");

export type Load<T> =
  | { state: "loading" }
  | { state: "ready"; data: T }
  | { state: "signed-out" }
  | { state: "missing" }
  | { state: "error"; message: string };

async function get<T>(path: string): Promise<Load<T>> {
  try {
    const res = await fetch(path, { headers: { accept: "application/json" }, credentials: "same-origin" });
    if (res.status === 401) return { state: "signed-out" };
    if (res.status === 404) return { state: "missing" };
    if (res.status >= 502 && res.status <= 504) return { state: "error", message: "The server is not running." };
    if (!res.ok) return { state: "error", message: `The server answered ${res.status}.` };
    if (!res.headers.get("content-type")?.includes("json")) return { state: "error", message: "The server is not running." };
    return { state: "ready", data: (await res.json()) as T };
  } catch {
    return { state: "error", message: "The server is not running." };
  }
}

function useLoad<T>(path: string, sample: () => T, enabled = true): Load<T> {
  const [load, setLoad] = useState<Load<T>>({ state: "loading" });
  useEffect(() => {
    let live = true;
    if (!enabled) return;
    if (isDemo()) setLoad({ state: "ready", data: sample() });
    else get<T>(path).then((next) => live && setLoad(next));
    return () => {
      live = false;
    };
  }, [path, enabled]);
  return load;
}

export const useMe = (enabled = true) => useLoad<Me>("/api/app/me", sampleMe, enabled);
export const useDashboard = () => useLoad<Dashboard>("/api/app/dashboard", sampleDashboard);
export const useProject = (name: string) => useLoad<Project>(`/api/app/project?name=${encodeURIComponent(name)}`, () => sampleProject(name));

/** Prompts for a date range (YYYY-MM-DD, both ends inclusive). An empty `from`, `to` or `project` is left out. */
export function usePrompts(from: string, to: string, project: string | null) {
  const query = [from && `from=${from}`, to && `to=${to}`, project && `project=${encodeURIComponent(project)}`].filter(Boolean).join("&");
  return useLoad<Prompts>(`/api/app/prompts${query ? `?${query}` : ""}`, () => samplePrompts(from, to, project));
}

/** Links inside the app keep the demo flag and which sample it shows. */
const demo = () => (isDemo() ? `demo=${encodeURIComponent(new URLSearchParams(window.location.search).get("demo") || "1")}` : "");
export const projectHref = (name: string) => `/app/project/?name=${encodeURIComponent(name)}${isDemo() ? `&${demo()}` : ""}`;
export const dashboardHref = () => `/app/${isDemo() ? `?${demo()}` : ""}`;
export const computersHref = () => `/app/computers/${isDemo() ? `?${demo()}` : ""}`;

/** The sidebar. Today and the analytics pages are one page with ?view=; computers has its own address. */
export const NAV = [
  ["today", "Today"],
  ["trends", "Trends"],
  ["projects", "Projects"],
  ["tools", "Languages & tools"],
  ["prompts", "Prompts"],
  ["habits", "Habits"],
  ["computers", "Computers"],
] as const;
export type NavId = (typeof NAV)[number][0];

/** Which sidebar entry the current address belongs to. A project's own page counts as Projects. */
export function here(): NavId {
  if (typeof window === "undefined") return "today";
  if (window.location.pathname.startsWith("/app/computers")) return "computers";
  if (window.location.pathname.startsWith("/app/project")) return "projects";
  const view = new URLSearchParams(window.location.search).get("view");
  return NAV.find(([id]) => id === view)?.[0] ?? "today";
}

export function navHref(id: NavId): string {
  if (id === "computers") return computersHref();
  if (id === "today") return dashboardHref();
  const base = dashboardHref();
  return `${base}${base.includes("?") ? "&" : "?"}view=${id}`;
}

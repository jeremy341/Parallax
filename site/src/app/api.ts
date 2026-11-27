import { useEffect, useState } from "react";
import type { Dashboard, Me, Project } from "./types";
import { sampleDashboard, sampleMe, sampleProject } from "./sample";
import { ApiError, jsonRequest } from "./http";

/** `?demo=1` shows sample data, clearly labelled. Without it, only the real server is used. */
export const isDemo = () => typeof window !== "undefined" && new URLSearchParams(window.location.search).has("demo");

export type Load<T> =
  | { state: "loading" }
  | { state: "ready"; data: T; stale?: string }
  | { state: "signed-out" }
  | { state: "missing" }
  | { state: "error"; message: string };

async function get<T>(path: string, signal: AbortSignal): Promise<Load<T>> {
  try {
    return { state: "ready", data: await jsonRequest<T>(path, { signal }) };
  } catch (error) {
    if (signal.aborted) throw error;
    if (error instanceof ApiError && error.status === 401) return { state: "signed-out" };
    if (error instanceof ApiError && error.status === 404) return { state: "missing" };
    return { state: "error", message: error instanceof Error ? error.message : "The server is unavailable." };
  }
}

export const refreshData = () => window.dispatchEvent(new Event("parallax:refresh"));

function useLoad<T>(path: string, sample: () => T, liveUpdates = false): Load<T> {
  const [load, setLoad] = useState<Load<T>>({ state: "loading" });
  useEffect(() => {
    let live = true;
    if (isDemo()) { setLoad({ state: "ready", data: sample() }); return; }
    const controller = new AbortController();
    let pending = false;
    let queued = false;
    let debounce: ReturnType<typeof setTimeout> | undefined;
    setLoad({ state: "loading" });
    const refresh = async () => {
      if (!live) return;
      if (pending) { queued = true; return; }
      pending = true;
      try {
        const next = await get<T>(path, controller.signal);
        if (live) setLoad((previous) => next.state === "error" && previous.state === "ready"
          ? { ...previous, stale: next.message } : next);
      } catch { /* Unmount aborts are deliberately ignored. */ }
      finally {
        pending = false;
        if (queued && live) { queued = false; schedule(); }
      }
    };
    const schedule = () => {
      clearTimeout(debounce);
      debounce = setTimeout(() => void refresh(), 300);
    };
    const visible = () => { if (document.visibilityState === "visible") schedule(); };
    void refresh();
    const events = liveUpdates && typeof EventSource !== "undefined" ? new EventSource("/me/live") : null;
    events?.addEventListener("snapshot", schedule);
    const poll = liveUpdates ? setInterval(visible, 30000) : undefined;
    window.addEventListener("parallax:refresh", schedule);
    window.addEventListener("online", schedule);
    document.addEventListener("visibilitychange", visible);
    return () => {
      live = false;
      controller.abort();
      events?.close();
      clearTimeout(debounce);
      clearInterval(poll);
      window.removeEventListener("parallax:refresh", schedule);
      window.removeEventListener("online", schedule);
      document.removeEventListener("visibilitychange", visible);
    };
  }, [path]);
  return load;
}

export const useMe = () => useLoad<Me>("/api/app/me", sampleMe);
export const useDashboard = () => useLoad<Dashboard>("/api/app/dashboard", sampleDashboard, true);
export const useProject = (name: string) => useLoad<Project>(`/api/app/project?name=${encodeURIComponent(name)}`, () => sampleProject(name), true);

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

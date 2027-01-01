import { createContext, createElement, useContext, useEffect, useRef, useState, useSyncExternalStore, type ReactNode } from "react";
import { liveFeed } from "./live-feed";
import { withRequestTimeout } from "./request-timeout";
import type { Dashboard, Me, Project, Prompts } from "./types";
import { sampleDashboard, sampleMe, sampleProject, samplePrompts } from "./sample";

/** `?demo=1` shows sample data, clearly labelled. Without it, only the real server is used. */
export const isDemo = (location?: string) => {
  if (location !== undefined) return new URL(location, "http://parallax.local").searchParams.has("demo");
  return typeof window !== "undefined" && new URLSearchParams(window.location.search).has("demo");
};

export type Load<T> =
  | { state: "loading" }
  | { state: "ready"; data: T }
  | { state: "signed-out" }
  | { state: "missing" }
  | { state: "error"; message: string };

const REQUEST_TIMEOUT_MS = 12_000;

async function get<T>(path: string, signal: AbortSignal): Promise<Load<T>> {
  try {
    const res = await fetch(path, { headers: { accept: "application/json" }, credentials: "same-origin", signal });
    if (res.status === 401) return { state: "signed-out" };
    if (res.status === 404) return { state: "missing" };
    if (res.status === 429) return { state: "error", message: "Too many tries. Wait a minute and reload." };
    if (res.status >= 502 && res.status <= 504) return { state: "error", message: "The server is temporarily unavailable. Try reloading the page." };
    if (!res.ok) return { state: "error", message: `The server answered ${res.status}.` };
    if (!res.headers.get("content-type")?.includes("json")) return { state: "error", message: "The server is temporarily unavailable. Try reloading the page." };
    return { state: "ready", data: (await res.json()) as T };
  } catch {
    return { state: "error", message: "The server is temporarily unavailable. Try reloading the page." };
  }
}

/** A new `revision` reads the same address again, keeping what is shown until the answer is in. */
export function useLoad<T>(path: string, sample: () => T, enabled = true, revision = 0): Load<T> {
  const [load, setLoad] = useState<Load<T>>({ state: "loading" });
  const shown = useRef("");
  useEffect(() => {
    if (!enabled) return;
    if (isDemo()) {
      setLoad({ state: "ready", data: sample() });
      return;
    }
    const controller = new AbortController();
    let active = true;
    if (shown.current !== path) setLoad({ state: "loading" });
    shown.current = path;
    const timeout = window.setTimeout(() => {
      setLoad({ state: "error", message: "The server took too long to respond. Try reloading the page." });
      controller.abort();
    }, REQUEST_TIMEOUT_MS);
    void get<T>(path, controller.signal).then((next) => {
      window.clearTimeout(timeout);
      if (active && !controller.signal.aborted) setLoad(next);
    });
    return () => {
      active = false;
      window.clearTimeout(timeout);
      controller.abort();
    };
  }, [path, enabled, revision]);
  return load;
}

/**
 * `load`, kept current while `enabled`: /me/live says when to read again, and the new figures replace the old ones in
 * place. It stops while the tab is hidden. Where it fails, the page stays as it was read.
 */
export function useLive<T>(load: Load<T>, path: string, enabled: boolean): Load<T> {
  const [next, setNext] = useState<{ from: Load<T>; load: Load<T> }>();
  const ready = load.state === "ready";
  // When this was read, to know whether coming back to it needs another read.
  const seen = useRef({ load, at: Date.now() });
  if (seen.current.load !== load) seen.current = { load, at: Date.now() };
  useEffect(() => {
    if (!enabled || !ready || isDemo() || typeof EventSource === "undefined") return;
    const controller = new AbortController();
    const feed = liveFeed(
      () => new EventSource("/me/live"),
      () => {
        void withRequestTimeout((signal) => get<T>(path, signal), REQUEST_TIMEOUT_MS, "timeout", controller.signal).then(
          // A failed read keeps what is shown; a signed-out one does not.
          (answer) => {
            if (!controller.signal.aborted && (answer.state === "ready" || answer.state === "signed-out")) setNext({ from: load, load: answer });
          },
          () => {},
        );
      },
      { now: () => Date.now(), set: (run, ms) => window.setTimeout(run, ms), clear: (timer) => window.clearTimeout(timer as number) },
      Date.now() - seen.current.at < 10_000,
    );
    const show = () => feed.show(document.visibilityState === "visible");
    show();
    document.addEventListener("visibilitychange", show);
    return () => {
      document.removeEventListener("visibilitychange", show);
      feed.stop();
      controller.abort();
    };
  }, [load, ready, enabled, path]);
  return next?.from === load ? next.load : load;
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
const demo = (location?: string) => {
  if (!isDemo(location)) return "";
  const search = location === undefined ? window.location.search : new URL(location, "http://parallax.local").search;
  return `demo=${encodeURIComponent(new URLSearchParams(search).get("demo") || "1")}`;
};
export const projectHref = (name: string, location?: string) => `/app/project/?name=${encodeURIComponent(name)}${isDemo(location) ? `&${demo(location)}` : ""}`;
export const dashboardHref = (location?: string) => `/app/${isDemo(location) ? `?${demo(location)}` : ""}`;
export const computersHref = (location?: string) => `/app/computers/${isDemo(location) ? `?${demo(location)}` : ""}`;
export const profileHref = (location?: string) => `/app/profile/${isDemo(location) ? `?${demo(location)}` : ""}`;
export const leaderboardHref = (location?: string) => "/app/leaderboard/" + (isDemo(location) ? "?" + demo(location) : "");
/** Friend boards. `query` picks one board or an invite. */
export const boardsHref = (query = "", location?: string) => {
  const all = [query, isDemo(location) && demo(location)].filter(Boolean).join("&");
  return `/app/boards/${all ? `?${all}` : ""}`;
};
/** A month or year. `query` names which; this month without one. */
export const recapHref = (query = "", location?: string) => {
  const all = [query, isDemo(location) && demo(location)].filter(Boolean).join("&");
  return `/app/recap/${all ? `?${all}` : ""}`;
};
export const replayHref = (date: string, location?: string) => `/app/replay/?date=${encodeURIComponent(date)}${isDemo(location) ? `&${demo(location)}` : ""}`;
/** The week a day is in; the running one without a day. */
export const weekHref = (day?: string, location?: string) => {
  const query = [day && `week=${encodeURIComponent(day)}`, isDemo(location) && demo(location)].filter(Boolean).join("&");
  return `/app/week/${query ? `?${query}` : ""}`;
};
export const settingsHref = (location?: string) => `/app/settings/${isDemo(location) ? `?${demo(location)}` : ""}`;

/** The sidebar. Today and the analytics pages are one page with ?view=; computers has its own address. */
export const NAV = [
  ["today", "Today"],
  ["week", "Week"],
  ["trends", "Trends"],
  ["projects", "Projects"],
  ["leaderboard", "Leaderboard"],
  ["tools", "Languages & tools"],
  ["prompts", "Prompts"],
  ["ai", "AI usage"],
  ["habits", "Habits"],
  ["computers", "Computers"],
] as const;
export type NavId = (typeof NAV)[number][0];

/** Which sidebar entry the current address belongs to. A project's own page counts as Projects. */
export function here(location?: string): NavId {
  if (location === undefined && typeof window === "undefined") return "today";
  const current = location === undefined ? `${window.location.pathname}${window.location.search}` : location;
  const url = new URL(current, "http://parallax.local");
  if (url.pathname === "/app/leaderboard/" || url.pathname === "/app/leaderboard") return "leaderboard";
  if (url.pathname.startsWith("/app/computers")) return "computers";
  if (url.pathname.startsWith("/app/boards")) return "leaderboard";
  if (url.pathname.startsWith("/app/week") || url.pathname.startsWith("/app/recap")) return "week";
  if (url.pathname.startsWith("/app/project")) return "projects";
  const view = url.searchParams.get("view");
  return NAV.find(([id]) => id !== "leaderboard" && id !== "week" && id === view)?.[0] ?? "today";
}

const subscribeToLocation = (callback: () => void) => {
  window.addEventListener("popstate", callback);
  window.addEventListener("parallax:navigate", callback);
  return () => {
    window.removeEventListener("popstate", callback);
    window.removeEventListener("parallax:navigate", callback);
  };
};

const LocationContext = createContext("/app/");

export function LocationProvider({ location, children }: { location: string; children: ReactNode }) {
  return createElement(LocationContext.Provider, { value: location }, children);
}

/** Re-render when a dashboard link or browser history changes the current URL. */
export function useLocation(serverLocation = "/app/") {
  const inheritedServerLocation = useContext(LocationContext);
  return useSyncExternalStore(
    subscribeToLocation,
    () => `${window.location.pathname}${window.location.search}${window.location.hash}`,
    () => serverLocation === "/app/" ? inheritedServerLocation : serverLocation,
  );
}

export function navHref(id: NavId, location?: string): string {
  if (id === "computers") return computersHref(location);
  if (id === "week") return weekHref(undefined, location);
  if (id === "leaderboard") return leaderboardHref(location);
  if (id === "today") return dashboardHref(location);
  const base = dashboardHref(location);
  return `${base}${base.includes("?") ? "&" : "?"}view=${id}`;
}

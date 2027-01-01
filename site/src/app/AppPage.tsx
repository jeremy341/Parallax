// Shared /app route island. Keeping dashboard destinations in this tree avoids a document
// navigation for sidebar links while preserving each route as a directly loadable URL.
// The page a URL opens with is bundled with its entry in ./entries; the others load when first visited.
// Every page's styles, in one file and one cascade order whichever page opens first.
import "./insights/insights.css";
import "./app-ui.css";
import "./activity-timeline.css";
import "./today/today.css";
import "./projects/projects.css";
import "./settings-ui.css";
import "./settings.css";
import "./staff/admin.css";
import "./review.css";
import { lazy, Suspense, type ComponentType, type ReactNode } from "react";
import { LocationProvider, useLocation } from "./api";
import { Gate, Shell } from "./Shell";
import { PageSkeleton } from "./ui/Skeleton";

export type AppRoute = "dashboard" | "computers" | "project" | "profile" | "settings" | "review" | "admin" | "leaderboard" | "replay" | "programs" | "week" | "boards" | "recap";

const initialPaths: Record<AppRoute, string> = {
  dashboard: "/app/",
  computers: "/app/computers/",
  project: "/app/project/",
  profile: "/app/profile/",
  settings: "/app/settings/",
  review: "/app/review/",
  admin: "/app/admin/",
  leaderboard: "/app/leaderboard/",
  replay: "/app/replay/",
  programs: "/app/programs/",
  week: "/app/week/",
  boards: "/app/boards/",
  recap: "/app/recap/",
};

function routeFor(location: string): AppRoute {
  const path = location.split(/[?#]/, 1)[0];
  if (path === "/app/leaderboard/" || path === "/app/leaderboard") return "leaderboard";
  if (path.startsWith("/app/computers")) return "computers";
  if (path.startsWith("/app/project")) return "project";
  if (path === "/app/profile/" || path === "/app/profile") return "profile";
  if (path === "/app/settings/" || path === "/app/settings") return "settings";
  if (path.startsWith("/app/review")) return "review";
  if (path.startsWith("/app/admin")) return "admin";
  if (path.startsWith("/app/replay")) return "replay";
  if (path.startsWith("/app/programs")) return "programs";
  if (path.startsWith("/app/week")) return "week";
  if (path.startsWith("/app/boards")) return "boards";
  if (path.startsWith("/app/recap")) return "recap";
  return "dashboard";
}

/** The sidebar around a page that isn't there yet. The account is left to the page, which asks for it itself. */
function Frame({ route, children, account }: { route: AppRoute; children: ReactNode; account?: { state: "loading" } }) {
  return (
    <Shell account={account} settingsPage={route === "settings"} profilePage={route === "profile"} programsPage={route === "programs"} staffPage={route === "review" || route === "admin" ? route : undefined}>
      {children}
    </Shell>
  );
}

// A download can fail when the network drops, or when a newer site has replaced the files this tab was built with.
function load(route: AppRoute, page: () => Promise<{ default: ComponentType }>) {
  return lazy(() => page().catch(() => ({
    default: () => (
      <Frame route={route}>
        <Gate load={{ state: "error", message: "Part of the app couldn't be downloaded." }}>{() => null}</Gate>
      </Frame>
    ),
  })));
}

const pages: Record<AppRoute, ComponentType> = {
  dashboard: load("dashboard", () => import("./DashboardPage")),
  computers: load("computers", () => import("./ComputersPage")),
  project: load("project", () => import("./ProjectPage")),
  profile: load("profile", () => import("./ProfilePage")),
  settings: load("settings", () => import("./SettingsPage")),
  review: load("review", () => import("./ReviewPage")),
  admin: load("admin", () => import("./StaffPage")),
  leaderboard: load("leaderboard", () => import("./LeaderboardPage")),
  replay: load("replay", () => import("./ReplayPage")),
  programs: load("programs", () => import("./ProgramsPage")),
  week: load("week", () => import("./WeekPage")),
  boards: load("boards", () => import("./BoardsPage")),
  recap: load("recap", () => import("./RecapPage")),
};

export default function AppPage({ initialPage, Initial }: { initialPage: AppRoute; Initial: ComponentType }) {
  const location = useLocation(initialPaths[initialPage]);
  const route = routeFor(location);
  const Page = pages[route];
  return (
    <LocationProvider location={location}>
      {route === initialPage ? <Initial /> : (
        <Suspense fallback={<Frame route={route} account={{ state: "loading" }}><PageSkeleton /></Frame>}>
          <Page />
        </Suspense>
      )}
    </LocationProvider>
  );
}

// Shared /app route island. Keeping dashboard destinations in this tree avoids a document
// navigation for sidebar links while preserving each route as a directly loadable URL.
import { LocationProvider, useLocation } from "./api";
import DashboardPage from "./DashboardPage";
import ComputersPage from "./ComputersPage";
import ProjectPage from "./ProjectPage";
import ProfilePage from "./ProfilePage";
import SettingsPage from "./SettingsPage";
import StaffPage from "./StaffPage";
import ReviewPage from "./ReviewPage";
import LeaderboardPage from "./LeaderboardPage";

type AppRoute = "dashboard" | "computers" | "project" | "profile" | "settings" | "review" | "admin" | "leaderboard";

const initialPaths: Record<AppRoute, string> = {
  dashboard: "/app/",
  computers: "/app/computers/",
  project: "/app/project/",
  profile: "/app/profile/",
  settings: "/app/settings/",
  review: "/app/review/",
  admin: "/app/admin/",
  leaderboard: "/app/leaderboard/",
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
  return "dashboard";
}

export default function AppPage({ initialPage }: { initialPage: AppRoute }) {
  const location = useLocation(initialPaths[initialPage]);
  let page;
  switch (routeFor(location)) {
    case "leaderboard": page = <LeaderboardPage />; break;
    case "computers": page = <ComputersPage />; break;
    case "project": page = <ProjectPage />; break;
    case "profile": page = <ProfilePage />; break;
    case "settings": page = <SettingsPage />; break;
    case "review": page = <ReviewPage />; break;
    case "admin": page = <StaffPage key="admin" section="admin" />; break;
    default: page = <DashboardPage />;
  }
  return <LocationProvider location={location}>{page}</LocationProvider>;
}

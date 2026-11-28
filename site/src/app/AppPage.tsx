// Shared /app route island. Keeping dashboard destinations in this tree avoids a document
// navigation for sidebar links while preserving each route as a directly loadable URL.
import { LocationProvider, useLocation } from "./api";
import DashboardPage from "./DashboardPage";
import ComputersPage from "./ComputersPage";
import ProjectPage from "./ProjectPage";
import StaffPage from "./StaffPage";
import ReviewPage from "./ReviewPage";

type AppRoute = "dashboard" | "computers" | "project" | "review" | "admin";

const initialPaths: Record<AppRoute, string> = {
  dashboard: "/app/",
  computers: "/app/computers/",
  project: "/app/project/",
  review: "/app/review/",
  admin: "/app/admin/",
};

function routeFor(location: string): AppRoute {
  const path = location.split(/[?#]/, 1)[0];
  if (path.startsWith("/app/computers")) return "computers";
  if (path.startsWith("/app/project")) return "project";
  if (path.startsWith("/app/review")) return "review";
  if (path.startsWith("/app/admin")) return "admin";
  return "dashboard";
}

export default function AppPage({ initialPage }: { initialPage: AppRoute }) {
  const location = useLocation(initialPaths[initialPage]);
  let page;
  switch (routeFor(location)) {
    case "computers": page = <ComputersPage />; break;
    case "project": page = <ProjectPage />; break;
    case "review": page = <ReviewPage />; break;
    case "admin": page = <StaffPage key="admin" section="admin" />; break;
    default: page = <DashboardPage />;
  }
  return <LocationProvider location={location}>{page}</LocationProvider>;
}

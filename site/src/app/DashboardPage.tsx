// Today and Projects have their own sidebar entries. Four analytics views belong to Insights.
import AiUsageView from "./AiUsageView";
import AnalyticsFrame from "./AnalyticsFrame";
import InsightsNavigation from "./InsightsNavigation";
import { isInsight } from "./dashboard-navigation";
import { Gate, Shell } from "./Shell";
import { here, useDashboard, useLive, useLocation } from "./api";
import DayView from "./DayView";
import HabitsView from "./HabitsView";
import ProjectsView from "./ProjectsView";
import PromptsView from "./PromptsView";
import ToolsView from "./ToolsView";
import TrendsView from "./TrendsView";
import type { Dashboard } from "./types";

const PAGES = {
  trends: ["Trends", TrendsView],
  projects: ["Projects", ProjectsView],
  tools: ["Languages and tools", ToolsView],
  prompts: ["Prompts", PromptsView],
  habits: ["Habits", HabitsView],
} as const;

function DashboardView({ data }: { data: Dashboard }) {
  const location = useLocation();
  const view = here(location);
  if (view === "ai") {
    return (
      <div className="grid min-w-0 gap-5">
        <InsightsNavigation current={view} location={location} />
        <AiUsageView today={data.today.date} />
      </div>
    );
  }
  if (view !== "today" && view !== "week" && view !== "computers" && view !== "leaderboard") {
    const [title, Page] = PAGES[view];
    return (
      <div className="grid min-w-0 gap-5">
        {isInsight(view) && <InsightsNavigation current={view} location={location} />}
        <AnalyticsFrame key={view} title={title} data={data}>
          {(props) => <Page {...props} />}
        </AnalyticsFrame>
      </div>
    );
  }
  const connection = new URLSearchParams(window.location.search);
  return (
    <div className="grid min-w-0 gap-3">
      {connection.get("connected") === "1" && (
        <p role="status" className="rounded-(--r-card) bg-card px-4 py-3 text-dim">
          This computer is connected{connection.get("hackatime") === "1" ? " and Hackatime is set up" : ""}. Parallax tracks in the background.
        </p>
      )}
      <DayView data={data} />
    </div>
  );
}

export default function DashboardPage() {
  const read = useDashboard();
  // Only Today changes as you watch it. What it last read is also what the other views start from.
  const load = useLive(read, "/api/app/dashboard", here(useLocation()) === "today");
  return (
    <Shell>
      <Gate load={load}>{(data) => <DashboardView data={data} />}</Gate>
    </Shell>
  );
}

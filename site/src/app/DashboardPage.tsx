// Today and Projects have their own sidebar entries. Four analytics views belong to Insights.
import AnalyticsFrame from "./AnalyticsFrame";
import InsightsNavigation from "./InsightsNavigation";
import { isInsight } from "./dashboard-navigation";
import { Gate, Shell } from "./Shell";
import { here, useDashboard, useLocation } from "./api";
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
  if (view !== "today" && view !== "computers") {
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
  const streak = data.streak_days;
  const connection = new URLSearchParams(window.location.search);
  return (
    <div className="grid min-w-0 gap-5">
      {connection.get("connected") === "1" && (
        <p role="status" className="rounded-(--r-card) bg-coal px-4 py-3 text-sm text-dim">
          This computer is connected{connection.get("hackatime") === "1" ? " and Hackatime is set up" : ""}. Parallax tracks in the background.
        </p>
      )}
      <div>
        <h1 className="ui-page-title !text-2xl !leading-tight !tracking-[-.04em] sm:!text-[32px]">Work time today</h1>
        <p className="mt-1 text-dim">
          What counted toward your time, and how long your agent ran.{streak > 0 && ` ${streak} ${streak === 1 ? "day" : "days"} in a row with counted time.`}
        </p>
      </div>
      <DayView data={data} />
      <p className="ui-caption !text-subtle">
        Counted work time includes manual editor activity, observed input, and separately labeled estimates for short work pauses or quiet reading. Agent runtime and unsupported gaps are not added.{" "}
        <a className="underline underline-offset-4 hover:text-ink" href="/docs/limitations/">Limitations</a>
      </p>
    </div>
  );
}

export default function DashboardPage() {
  const load = useDashboard();
  return (
    <Shell>
      <Gate load={load}>{(data) => <DashboardView data={data} />}</Gate>
    </Shell>
  );
}

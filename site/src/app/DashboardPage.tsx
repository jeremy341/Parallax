// Today and Projects have their own sidebar entries. Four analytics views belong to Insights.
import AnalyticsFrame from "./AnalyticsFrame";
import InsightsNavigation from "./InsightsNavigation";
import { isInsight } from "./dashboard-navigation";
import { Gate, Shell } from "./Shell";
import { here, useDashboard, useLocation } from "./api";
import DayView from "./DayView";
import { duration } from "./format";
import { usualDay } from "./analytics";
import { usualDayFromDays } from "./today/usual-day";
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
  if (view !== "today" && view !== "computers" && view !== "leaderboard") {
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
  const history = data.history;
  const usual = history === undefined ? usualDayFromDays(data.days, data.today.date) : usualDay(history, data.today.date);
  const usualMinutes = usual && usual.weeks > 0 ? Math.floor(usual.average_s / 60) : 0;
  const difference = Math.floor(data.today.counted_s / 60) - usualMinutes;
  return (
    <div className="grid min-w-0 gap-5">
      {connection.get("connected") === "1" && (
        <p role="status" className="rounded-(--r-card) bg-card px-4 py-3 text-sm text-dim">
          This computer is connected{connection.get("hackatime") === "1" ? " and Hackatime is set up" : ""}. Parallax tracks in the background.
        </p>
      )}
      <header className="today-page-heading">
        <div className="min-w-0">
          <p className="today-page-kicker">Today</p>
          <h1 className="ui-page-title today-page-title">{duration(data.today.counted_s)} counted today</h1>
          <p className="mt-1 text-dim">Your counted work time and agent runtime, shown separately.</p>
        </div>
        <div className="today-page-highlights" aria-label="Today at a glance">
          {streak > 0 && <span className="today-highlight today-highlight-streak"><span aria-hidden="true">↗</span>{streak} {streak === 1 ? "day" : "days"} in a row</span>}
          {usual.weeks > 0 && (
            <span className="today-highlight">
              {difference === 0 ? "About your usual day so far" : `${duration(Math.abs(difference) * 60)} ${difference > 0 ? "more" : "less"} than usual so far`}
            </span>
          )}
        </div>
      </header>
      <DayView data={data} />
      <p className="ui-caption !text-subtle">
        Counted work time includes editor, terminal and testing activity, and separately labeled estimates for writing prompts, reading replies and short work pauses. Agent runtime and unsupported gaps are not added.{" "}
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

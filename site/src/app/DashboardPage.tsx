// The dashboard: Today (one day seen twice) and the analytics pages, chosen in the sidebar with ?view=.
import { ProjectLabels } from "./ProjectIdentity";
import AnalyticsFrame from "./AnalyticsFrame";
import { Gate, Shell } from "./Shell";
import { here, useDashboard } from "./api";
import DayView from "./DayView";
import HabitsView from "./HabitsView";
import ProjectsView from "./ProjectsView";
import ToolsView from "./ToolsView";
import TrendsView from "./TrendsView";
import type { Dashboard } from "./types";
import { buttonClass } from "./ui/Button";

const PAGES = {
  trends: ["Trends", TrendsView],
  projects: ["Projects", ProjectsView],
  tools: ["Languages and tools", ToolsView],
  habits: ["Habits", HabitsView],
} as const;

function DashboardView({ data }: { data: Dashboard }) {
  const view = here();
  if (view !== "today" && view !== "computers") {
    const [title, Page] = PAGES[view];
    return (
      <AnalyticsFrame title={title} data={data}>
        {(props) => <Page {...props} />}
      </AnalyticsFrame>
    );
  }
  const streak = data.streak_days;
  return (
    <div className="grid min-w-0 gap-3">
      <div>
        <h1 className="ui-page-title">Your day, seen twice</h1>
        <p className="mt-1 text-dim">
          You and your agent, on the same clock.{streak > 0 && ` ${streak} ${streak === 1 ? "day" : "days"} in a row with counted time.`}
        </p>
      </div>
      {data.devices.length === 0 && <section className="ui-widget !p-5" aria-label="Start tracking">
        <h2 className="ui-label">Connect your first computer</h2>
        <p className="text-dim">Your real activity will appear here after the tracker connects. Review the collection settings and run a short first session.</p>
        <a className={`${buttonClass("primary")} w-fit`} href="/app/setup/">Set up passive tracking</a>
      </section>}
      <DayView data={data} />
      <p className="ui-caption !text-subtle">Updated {new Date(data.generated_at * 1000).toLocaleTimeString()}. Live updates are enabled.{data.range && ` Calendar timezone: ${data.range.timezone}.`}</p>
      <p className="ui-caption !text-subtle">
        Counted time comes from your input and the window in front of you, plus short joined gaps. It does not show that you were paying attention.{" "}
        <a className="underline underline-offset-4 hover:text-ink" href="/docs/limitations/">Limitations</a>
      </p>
    </div>
  );
}

export default function DashboardPage() {
  const load = useDashboard();
  return (
    <Shell>
      <Gate load={load}>{(data) => <ProjectLabels.Provider value={data.project_labels ?? {}}><DashboardView data={data} /></ProjectLabels.Provider>}</Gate>
    </Shell>
  );
}

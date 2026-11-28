import { INSIGHT_VIEWS, insightHref, type InsightView } from "./dashboard-navigation";
import { navigateWithinApp } from "./Shell";

export default function InsightsNavigation({ current, location }: { current: InsightView; location: string }) {
  return (
    <nav aria-label="Insights sections" className="grid w-full grid-cols-2 gap-1 rounded-(--r) bg-coal p-1 sm:flex sm:w-fit sm:flex-wrap">
      {INSIGHT_VIEWS.map(([id, label]) => (
        <a
          key={id}
          className="ui-nav-row min-h-10 min-w-0 justify-center text-center"
          aria-current={id === current ? "page" : undefined}
          href={insightHref(id, location)}
          onClick={navigateWithinApp}
        >
          {label}
        </a>
      ))}
    </nav>
  );
}

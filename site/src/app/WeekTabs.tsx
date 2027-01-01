// The two look-backs: one week, or a month or year.
import { recapHref, useLocation, weekHref } from "./api";
import { navigateWithinApp } from "./Shell";

export default function WeekTabs({ current }: { current: "week" | "recap" }) {
  const location = useLocation();
  const tabs = [["week", "Week", weekHref(undefined, location)], ["recap", "Month and year", recapHref("", location)]] as const;
  return (
    <nav className="ui-segmented w-fit" aria-label="Look back by">
      {tabs.map(([id, label, href]) => (
        <a key={id} className="ui-segment" aria-current={id === current ? "page" : undefined} href={href} onClick={navigateWithinApp}>{label}</a>
      ))}
    </nav>
  );
}

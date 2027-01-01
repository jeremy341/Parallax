// The two boards: everyone with a public profile, and the ones friends made.
import { boardsHref, leaderboardHref, useLocation } from "./api";
import { navigateWithinApp } from "./Shell";

export default function LeaderboardTabs({ current }: { current: "everyone" | "friends" }) {
  const location = useLocation();
  const tabs = [["everyone", "Everyone", leaderboardHref(location)], ["friends", "Friends", boardsHref("", location)]] as const;
  return (
    <nav className="ui-segmented w-fit" aria-label="Which leaderboard">
      {tabs.map(([id, label, href]) => (
        <a key={id} className="ui-segment" aria-current={id === current ? "page" : undefined} href={href} onClick={navigateWithinApp}>{label}</a>
      ))}
    </nav>
  );
}

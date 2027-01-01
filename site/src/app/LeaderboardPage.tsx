import { isDemo, useLoad, useLocation } from "./api";
import { duration } from "./format";
import LeaderboardTabs from "./LeaderboardTabs";
import { Gate, Shell, navigateWithinApp } from "./Shell";
import { DataTable } from "./ui/DataTable";
import { EmptyState } from "./ui/EmptyState";
import { PageHead } from "./ui/calm";
import { Widget } from "./ui/Widget";
import { sampleLeaderboard, type SampleLeaderboardRow } from "./sample";

const periods = [["today", "Today"], ["week", "Last 7 days"]] as const;

export default function LeaderboardPage() {
  const location = useLocation();
  const params = new URL(location, "https://parallax.local").searchParams;
  const period = params.get("period") === "week" ? "week" : "today";
  const demo = isDemo(location);
  const load = useLoad<SampleLeaderboardRow[]>("/api/app/leaderboard?period=" + period, () => sampleLeaderboard(period));
  const switchPeriod = (value: string) => {
    const next = new URLSearchParams();
    if (value === "week") next.set("period", value);
    if (demo) next.set("demo", params.get("demo") || "1");
    return "/app/leaderboard/" + (next.size ? "?" + next : "");
  };
  const caption = period === "week" ? "Leaderboard for the last seven days" : "Leaderboard for today";
  return (
    <Shell>
      <div className="grid min-w-0 gap-3">
        <LeaderboardTabs current="everyone" />
        <PageHead title="Leaderboard" actions={
          <nav className="ui-segmented" aria-label="Leaderboard period">
            {periods.map(([id, label]) => <a className="ui-segment" aria-current={id === period ? "page" : undefined}
              key={id} href={switchPeriod(id)} onClick={navigateWithinApp}>{label}</a>)}
          </nav>
        }>Ranked by counted work time. Agent runtime is not added.</PageHead>
        <Gate load={load}>{(rows) => (
          <Widget title="Rankings">
            {rows.length ? (
              <DataTable caption={caption}>
                <thead><tr><th scope="col">Rank</th><th scope="col">Participant</th><th scope="col" className="num">Counted time</th><th scope="col" className="num">Streak</th></tr></thead>
                <tbody>
                  {rows.map(row => <tr key={row.username}>
                    <td className="tabular-nums text-dim">{row.rank}</td>
                    <th scope="row">{demo ? row.name : <a className="underline-offset-4 hover:underline" href={"/@" + encodeURIComponent(row.username)}>{row.name}</a>}</th>
                    <td className="num">
                      <span className="leader-time"><span className="series-track" aria-hidden="true"><i style={{ width: `${(row.counted_s / Math.max(...rows.map((r) => r.counted_s), 1)) * 100}%` }} /></span>{duration(row.counted_s)}</span>
                    </td>
                    <td className="num text-dim">{row.streak_days ? row.streak_days + "d" : "–"}</td>
                  </tr>)}
                </tbody>
              </DataTable>
            ) : <EmptyState title="Nobody is on the leaderboard yet" text="Only counted work from people with public profiles appears here." />}
            <p className="ui-caption mt-3">Only people with public profiles appear. <a className="underline underline-offset-4" href={demo ? "/app/settings/?demo=1" : "/app/settings/"} onClick={navigateWithinApp}>Manage profile visibility</a></p>
          </Widget>
        )}</Gate>
      </div>
    </Shell>
  );
}

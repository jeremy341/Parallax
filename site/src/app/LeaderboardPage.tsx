import { isDemo, useLoad, useLocation } from "./api";
import { duration } from "./format";
import { Gate, Shell, navigateWithinApp } from "./Shell";
import { DataTable } from "./ui/DataTable";
import { EmptyState } from "./ui/EmptyState";
import { PageHero } from "./ui/Hero";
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
      <div className="grid min-w-0 gap-5">
        <PageHero>
          <div className="flex flex-wrap items-start justify-between gap-x-8 gap-y-4">
            <div>
              <h1 className="hero-title">Leaderboard</h1>
              <p className="hero-line">Ranked by counted work time. Agent runtime is not added.</p>
            </div>
            <nav className="hero-switch" aria-label="Leaderboard period">
              {periods.map(([id, label]) => <a aria-current={id === period ? "page" : undefined}
                key={id} href={switchPeriod(id)} onClick={navigateWithinApp}>{label}</a>)}
            </nav>
          </div>
          {load.state === "ready" && load.data.length > 0 && <Podium rows={load.data.slice(0, 3)} />}
        </PageHero>
        <Gate load={load}>{(rows) => (
          <Widget title="Rankings">
            {rows.length ? (
              <DataTable caption={caption}>
                <thead><tr><th scope="col">Rank</th><th scope="col">Participant</th><th scope="col" className="num">Counted time</th><th scope="col" className="num">Streak</th></tr></thead>
                <tbody>
                  {rows.map(row => <tr key={row.username}>
                    <td className="tabular-nums text-dim">{row.rank}</td>
                    <th scope="row">{demo ? row.name : <a className="underline-offset-4 hover:underline" href={"/@" + encodeURIComponent(row.username)}>{row.name}</a>}</th>
                    <td className="num font-semibold">{duration(row.counted_s)}</td>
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

/** The first three as slabs, each as tall as its counted time against the first. The table below says the same. */
function Podium({ rows }: { rows: SampleLeaderboardRow[] }) {
  const most = Math.max(...rows.map((row) => row.counted_s), 1);
  return (
    <ol className="podium" aria-hidden="true">
      {rows.map((row) => (
        <li key={row.username}>
          <span className="podium-time">{duration(row.counted_s)}</span>
          <span className="podium-slab" style={{ height: `${Math.max(8, (row.counted_s / most) * 120)}px` }}>{row.rank}</span>
          <span className="podium-name">{row.name}</span>
        </li>
      ))}
    </ol>
  );
}

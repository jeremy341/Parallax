import type { FormEvent } from "react";
import { isDemo, useLoad, useLocation } from "./api";
import { duration } from "./format";
import { leaderboardFrom, leaderboardQuery, PERIODS, type LeaderboardAsk } from "./leaderboard-query";
import LeaderboardTabs from "./LeaderboardTabs";
import { Gate, goTo, Shell, navigateWithinApp } from "./Shell";
import { Button } from "./ui/Button";
import { DataTable } from "./ui/DataTable";
import { EmptyState } from "./ui/EmptyState";
import { PageHead } from "./ui/calm";
import { Widget } from "./ui/Widget";
import { sampleLeaderboard, sampleLeaderboardLanguages, type SampleLeaderboardRow } from "./sample";

export default function LeaderboardPage() {
  const location = useLocation();
  const params = new URL(location, "https://parallax.local").searchParams;
  const ask = leaderboardFrom(params);
  const { period, language, find } = ask;
  const demo = isDemo(location);
  const load = useLoad<SampleLeaderboardRow[]>(`/api/app/leaderboard?${leaderboardQuery(ask)}`, () => sampleLeaderboard(period, find));
  const href = (change: Partial<LeaderboardAsk>) => {
    const next = new URLSearchParams(leaderboardQuery({ ...ask, ...change }));
    if (next.get("period") === "today") next.delete("period");
    if (demo) next.set("demo", params.get("demo") || "1");
    return "/app/leaderboard/" + (next.size ? "?" + next : "");
  };
  const span = PERIODS.find(([id]) => id === period)![1].toLowerCase();
  const search = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    goTo(href({ find: String(new FormData(event.currentTarget).get("find") ?? "").trim() }));
  };
  return (
    <Shell>
      <div className="grid min-w-0 gap-3">
        <LeaderboardTabs current="everyone" />
        <PageHead title="Leaderboard" actions={
          <nav className="ui-segmented" aria-label="Leaderboard period">
            {PERIODS.map(([id, label]) => <a className="ui-segment" aria-current={id === period ? "page" : undefined}
              key={id} href={href({ period: id })} onClick={navigateWithinApp}>{label}</a>)}
          </nav>
        }>Ranked by counted work time, by UTC dates. Agent runtime is not added.</PageHead>
        <div className="flex flex-wrap items-end gap-2">
          {period !== "today" && <Languages period={period} current={language} choose={(value) => goTo(href({ language: value }))} />}
          <form className="flex min-w-0 flex-wrap items-end gap-2" role="search" onSubmit={search}>
            <label className="grid min-w-0 gap-1">
              <span className="ui-caption">Find a person</span>
              <input key={find} name="find" type="search" maxLength={64} defaultValue={find} placeholder="Name or username" className="ui-control w-56 max-w-full" />
            </label>
            <Button type="submit">Find</Button>
          </form>
          {find && <a className="ui-link ui-caption self-center" href={href({ find: "" })} onClick={navigateWithinApp}>Show the top 100</a>}
        </div>
        <Gate load={load}>{(rows) => (
          <Widget title={find ? `People matching “${find}”` : "Rankings"} meta={language ? `Time in ${language}, as editor plugins reported it. Refreshed every 10 minutes.` : undefined}>
            {rows.length ? (
              <DataTable caption={`${language ? `${language} leaderboard` : "Leaderboard"}, ${span}`}>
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
            ) : find ? <EmptyState title="Nobody found" text="Only people with a public profile and counted time in this period are ranked." />
              : <EmptyState title="Nobody is on the leaderboard yet" text="Only counted work from people with public profiles appears here." />}
            <p className="ui-caption mt-3">Only people with public profiles appear. <a className="underline underline-offset-4" href={demo ? "/app/settings/?demo=1" : "/app/settings/"} onClick={navigateWithinApp}>Manage profile visibility</a></p>
          </Widget>
        )}</Gate>
      </div>
    </Shell>
  );
}

function Languages({ period, current, choose }: { period: "week" | "month"; current: string; choose: (language: string) => void }) {
  const load = useLoad<string[]>(`/api/app/leaderboard/languages?period=${period}`, sampleLeaderboardLanguages);
  const list = load.state === "ready" ? load.data : [];
  // A language named in the address stays chosen while the list loads, or when nobody has it any more.
  const options = current && !list.includes(current) ? [current, ...list] : list;
  if (!options.length) return null;
  return (
    <label className="grid gap-1">
      <span className="ui-caption">Language</span>
      <select className="ui-control" value={current} onChange={(e) => choose(e.target.value)}>
        <option value="">All</option>
        {options.map((language) => <option key={language} value={language}>{language}</option>)}
      </select>
    </label>
  );
}

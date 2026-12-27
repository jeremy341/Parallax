import Link from "next/link";
import { DecisionsChart } from "@/components/records/DecisionsChart";
import { ReviewerTable } from "@/components/records/ReviewerTable";
import { Card, EmptyState } from "@/components/ui";
import { count, hours, since } from "@/lib/format";
import { programHref } from "@/lib/nav";
import type { Search } from "@/lib/queue";
import { getApi, pageDesk } from "@/lib/server";
import { barTotal, chartBars } from "@/lib/stats";

export const metadata = { title: "Stats" };

const RANGES = [[7, "7 days"], [30, "30 days"], [0, "All time"]] as const;

export default async function StatsPage({ params, searchParams }: { params: Promise<{ program: string }>; searchParams: Promise<Search> }) {
  const [{ program }, search] = await Promise.all([params, searchParams]);
  const desk = await pageDesk(program, "stats");
  if (!desk) return null;
  const days = RANGES.find(([d]) => String(d) === search.days)?.[0] ?? 30;
  const stats = await (await getApi()).stats(desk.slug, { days });
  const t = stats.totals;
  const bars = chartBars(stats.by_day, days);
  const tiles: [string, string][] = [
    ["Approved", count(t.approved)],
    ["Changes asked", count(t.changes)],
    ["Not accepted", count(t.rejected)],
    ["Waiting now", count(t.waiting)],
    ["Hours approved", hours(t.approved_secs)],
    ["Hours claimed", hours(t.claimed_secs)],
    ["Typical wait", t.median_wait_secs === null ? "-" : hours(t.median_wait_secs)],
    ["Oldest waiting", t.oldest_ms === null ? "-" : since(t.oldest_ms)],
  ];
  return (
    <div className="rv-column">
      <nav className="rv-segmented self-start" aria-label="Time span">
        {RANGES.map(([d, label]) => (
          <Link key={d} href={`${programHref(desk.slug, "stats")}?days=${d}`} aria-current={d === days ? "page" : undefined} scroll={false}>{label}</Link>
        ))}
      </nav>
      <dl className="rv-tiles">
        {tiles.map(([label, value]) => (
          <div key={label}><dt>{label}</dt><dd>{value}</dd></div>
        ))}
      </dl>
      <Card>
        <h2 className="hc-heading mb-3">Decisions {bars.some((b) => b.from !== b.to) ? "per week" : "per day"}</h2>
        {bars.some((b) => barTotal(b) > 0) ? <DecisionsChart bars={bars} /> : <EmptyState title="No decisions in this time." />}
      </Card>
      <Card flush>
        <h2 className="hc-heading px-4 pt-4 pb-1">{desk.you.can.lead ? "Reviewers" : "Yours"}</h2>
        {stats.reviewers.length ? <ReviewerTable slug={desk.slug} rows={stats.reviewers} /> : <EmptyState title="Nothing yet." />}
      </Card>
    </div>
  );
}

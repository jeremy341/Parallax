// One member: what they decided, and their latest decisions. Leads see anybody, others themselves.
import Link from "next/link";
import { notFound } from "next/navigation";
import { LogTable } from "@/components/records/LogTable";
import { took } from "@/components/records/ReviewerTable";
import { Card, EmptyState, PageHeader } from "@/components/ui";
import { programHref } from "@/lib/nav";
import { ROLE_LABEL } from "@/lib/roles";
import { getApi, pageDesk } from "@/lib/server";

export const metadata = { title: "Member" };

export default async function MemberPage({ params }: { params: Promise<{ program: string; username: string }> }) {
  const { program, username: raw } = await params;
  const username = decodeURIComponent(raw);
  const desk = await pageDesk(program, "team");
  if (!desk) return null;
  if (!desk.you.can.lead && username !== desk.you.username) notFound();
  const api = await getApi();
  const [team, stats, log] = await Promise.all([api.team(desk.slug), api.stats(desk.slug, { days: 0 }), api.log(desk.slug, { reviewer: username, size: 10 })]);
  const member = team.members.find((m) => m.username === username);
  if (!member) notFound();
  const row = stats.reviewers.find((r) => r.username === username);
  const tiles: [string, string | number][] = row ? [
    ["Approved", row.approved], ["Changes asked", row.changes], ["Not accepted", row.rejected],
    ["Confirmed", row.confirmed], ["Sent back", row.sent_back], ["Typical time", took(row.median_secs)],
  ] : [];
  return (
    <>
      <PageHeader title={member.name ?? `@${username}`} description={`@${username} · ${ROLE_LABEL[member.role]}`} />
      <div className="rv-column">
        <Link className="hc-link self-start" href={programHref(desk.slug, "team")}>Back to the team</Link>
        {tiles.length > 0 && (
          <dl className="rv-tiles">
            {tiles.map(([label, value]) => <div key={label}><dt>{label}</dt><dd>{value}</dd></div>)}
          </dl>
        )}
        <Card flush>
          <h2 className="hc-heading px-4 pt-4 pb-1">Recent decisions</h2>
          {log.rows.length ? <LogTable slug={desk.slug} rows={log.rows} names={desk.names} /> : <EmptyState title="No decisions yet." />}
        </Card>
      </div>
    </>
  );
}

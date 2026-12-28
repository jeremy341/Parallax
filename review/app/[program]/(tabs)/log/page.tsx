import Form from "next/form";
import { AutoSelect } from "@/components/queue/AutoSelect";
import { LogTable } from "@/components/records/LogTable";
import { Button, Card, EmptyState, Pagination } from "@/components/ui";
import { count } from "@/lib/format";
import { programHref } from "@/lib/nav";
import { queueHref, type Search } from "@/lib/queue";
import { getApi, pageDesk } from "@/lib/server";
import { OUTCOME } from "@/lib/status";

export const metadata = { title: "Reviewer log" };

const text = (value: Search[string]) => (typeof value === "string" ? value.trim().slice(0, 100) : "");

export default async function LogPage({ params, searchParams }: { params: Promise<{ program: string }>; searchParams: Promise<Search> }) {
  const [{ program }, search] = await Promise.all([params, searchParams]);
  const desk = await pageDesk(program, "log");
  if (!desk) return null;
  const { lead } = desk.you.can;
  const query = { reviewer: lead ? text(search.reviewer) : "", outcome: text(search.outcome), q: text(search.q), page: Math.max(1, Number(text(search.page)) || 1) };
  const log = await (await getApi()).log(desk.slug, query);
  const path = programHref(desk.slug, "log");
  const filtered = Boolean(query.reviewer || query.outcome || query.q);
  return (
    <div className="rv-column">
      <p className="hc-muted">
        {lead ? "Every decision, newest first." : "Your own decisions, newest first. Leads see everyone's."} The desk notes whether the repository and demo were opened from it, and for how long the submission was open.
      </p>
      <Card flush>
        <div className="hc-toolbar">
          <Form key={JSON.stringify(query)} action={path} className="rv-actions">
            <input className="hc-input w-48" type="search" name="q" defaultValue={query.q} aria-label="Search the log" placeholder="Title or name" />
            <Button type="submit" variant="outline" small>Search</Button>
            {lead && (
              <AutoSelect name="reviewer" defaultValue={query.reviewer} aria-label="Reviewer">
                <option value="">Every reviewer</option>
                {log.reviewers.map((r) => <option key={r.username} value={r.username}>{r.name ?? `@${r.username}`}</option>)}
              </AutoSelect>
            )}
            <AutoSelect name="outcome" defaultValue={query.outcome} aria-label="Outcome">
              <option value="">Every outcome</option>
              {Object.entries(OUTCOME).map(([value, [label]]) => <option key={value} value={value}>{label}</option>)}
            </AutoSelect>
          </Form>
          <span className="hc-muted ml-auto text-sm">{count(log.total)} {log.total === 1 ? "decision" : "decisions"}</span>
        </div>
        {log.rows.length ? <LogTable slug={desk.slug} rows={log.rows} names={desk.names} /> : <EmptyState title={filtered ? "No decisions match." : "No decisions yet."} />}
      </Card>
      <Pagination page={log.page} pages={Math.ceil(log.total / log.size)} hrefFor={(page) => queueHref(path, { ...query, page })} />
    </div>
  );
}

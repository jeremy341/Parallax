import { Card, EmptyState, Pagination, Table } from "@/components/ui";
import { who } from "@/lib/format";
import { programHref } from "@/lib/nav";
import { queueHref, type Search } from "@/lib/queue";
import { getApi, pageDesk } from "@/lib/server";
import { stamp } from "@/lib/desk/time";

export const metadata = { title: "Audit" };

export default async function AuditPage({ params, searchParams }: { params: Promise<{ program: string }>; searchParams: Promise<Search> }) {
  const [{ program }, search] = await Promise.all([params, searchParams]);
  const desk = await pageDesk(program, "audit");
  if (!desk) return null;
  const log = await (await getApi()).audit(desk.slug, { page: Math.max(1, Number(search.page) || 1) });
  const path = programHref(desk.slug, "audit");
  return (
    <div className="rv-column">
      <p className="hc-muted">Changes to the program and its team. Nothing here can be edited. Times are UTC.</p>
      <Card flush>
        {log.rows.length ? (
          <div className="rv-stack">
            <Table headers={["When", "Who", "What", "Detail"]}>
              {log.rows.map((row, i) => (
                <tr key={`${row.at_ms}-${i}`}>
                  <td className="whitespace-nowrap">{stamp(row.at_ms)}</td>
                  <td data-label="Who">{row.by ? who(row.by, desk.names) : "-"}</td>
                  <td data-label="What">{row.text}</td>
                  <td data-label={row.detail ? "Detail" : ""}><div className="rv-clip">{row.detail}</div></td>
                </tr>
              ))}
            </Table>
          </div>
        ) : <EmptyState title="Nothing yet." />}
      </Card>
      <Pagination page={log.page} pages={Math.ceil(log.total / log.size)} hrefFor={(page) => queueHref(path, { page })} />
    </div>
  );
}

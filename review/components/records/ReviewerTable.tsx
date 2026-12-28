// What each reviewer decided. Leads see everyone, others their own row.
import Link from "next/link";
import { date, since } from "@/lib/format";
import { programHref } from "@/lib/nav";
import type { Stats } from "@/lib/types";
import { Table } from "../ui";

export const memberHref = (slug: string, username: string) => programHref(slug, `team/${encodeURIComponent(username)}`);
export const took = (secs: number | null) => (secs === null ? "-" : secs < 3600 ? `${Math.max(1, Math.round(secs / 60))}m` : `${Math.round(secs / 3600)}h`);

export function ReviewerTable({ slug, rows }: { slug: string; rows: Stats["reviewers"] }) {
  const heads = ["Approved", "Changes asked", "Not accepted", "Confirmed", "Sent back", "Typical time", "Last decision"];
  return (
    <div className="rv-stack">
      <Table headers={["Reviewer", ...heads]}>
        {rows.map((r) => (
          <tr key={r.username}>
            <td><Link className="hc-link font-semibold" href={memberHref(slug, r.username)}>{r.name ?? `@${r.username}`}</Link></td>
            {[r.approved, r.changes, r.rejected, r.confirmed, r.sent_back, took(r.median_secs)].map((value, i) => (
              <td key={heads[i]} data-label={heads[i]}>{value}</td>
            ))}
            <td data-label="Last decision" className="whitespace-nowrap">{r.last_ms === null ? "-" : <span title={date(r.last_ms)}>{since(r.last_ms)} ago</span>}</td>
          </tr>
        ))}
      </Table>
    </div>
  );
}

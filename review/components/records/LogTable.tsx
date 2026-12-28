// Decisions as they were made, with what the reviewer opened first.
import Link from "next/link";
import { date, hours, who } from "@/lib/format";
import { submissionHref } from "@/lib/nav";
import { OUTCOME } from "@/lib/status";
import type { LogRow } from "@/lib/types";
import { Badge, Table } from "../ui";

function openedText(opened: LogRow["opened"]): string {
  if (!opened) return "Not noted";
  const what = [opened.repo && "repository", opened.demo && "demo"].filter(Boolean).join(" and ") || "neither link";
  const time = opened.secs < 60 ? `${opened.secs}s` : hours(opened.secs);
  return `Opened ${what}, ${time} on the page`;
}

export function LogTable({ slug, rows, names }: { slug: string; rows: LogRow[]; names?: Record<string, string> }) {
  return (
    <div className="rv-stack">
      <Table headers={["Submission", "Reviewer", "Decision", "Hours", "Before deciding", "Message and note", "When"]}>
        {rows.map((row) => {
          const [label, tone] = OUTCOME[row.outcome] ?? [row.outcome, "neutral"];
          return (
            <tr key={row.id}>
              <td>
                <Link className="hc-link font-semibold" href={submissionHref(slug, row.submission_id, "done")} prefetch={false}>{row.title}</Link>
                <div className="hc-muted text-xs">@{row.username} · round {row.round}</div>
              </td>
              <td data-label="Reviewer" className="whitespace-nowrap">{who(row.reviewer, names)}</td>
              <td data-label="Decision">
                <Badge tone={tone}>{label}</Badge>
                {row.state === "held" && <div className="hc-muted text-xs">Waits for a second look</div>}
                {row.state === "returned" && <div className="hc-muted text-xs">Sent back</div>}
              </td>
              <td data-label="Hours" className="whitespace-nowrap">{row.outcome === "approved" && row.approved_secs !== null ? `${hours(row.approved_secs)} of ${hours(row.claimed_secs)}` : `${hours(row.claimed_secs)} claimed`}</td>
              <td data-label="Before deciding" className="text-xs">{openedText(row.opened)}</td>
              <td data-label={row.message || row.note ? "Message" : ""}>
                <div className="rv-clip text-xs">
                  {row.message || (!row.note && <span className="hc-muted max-sm:hidden">-</span>)}
                  {row.note && <div className="hc-muted">Note: {row.note}</div>}
                </div>
              </td>
              <td data-label="When" className="whitespace-nowrap">{date(row.at_ms)}</td>
            </tr>
          );
        })}
      </Table>
    </div>
  );
}

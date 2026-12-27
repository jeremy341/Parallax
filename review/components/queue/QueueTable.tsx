"use client";

// The queue's table; on a phone each row is a small block (styles/queue.css). Adapted from loadout's ReviewTable; see NOTICE.md.
import Link from "next/link";
import { useRouter } from "next/navigation";
import type { MouseEvent } from "react";
import { date, hours, since } from "@/lib/format";
import { submissionHref } from "@/lib/nav";
import type { QueueRow, Show, Status } from "@/lib/types";
import { Badge, EmptyState, Table, type Tone } from "../ui";

export const STATUS: Record<Status, [string, Tone]> = {
  waiting: ["Waiting", "neutral"],
  second_look: ["Second look", "accent"],
  ban_proposed: ["Ban proposed", "danger"],
  approved: ["Approved", "success"],
  rejected: ["Not accepted", "danger"],
  changes: ["Changes asked", "warning"],
  withdrawn: ["Withdrawn", "neutral"],
};

/** A click on a link, or one that asks for a new tab, is the browser's to handle. */
export function opensRow(event: { defaultPrevented: boolean; button: number; ctrlKey: boolean; metaKey: boolean; shiftKey: boolean; altKey: boolean; target: unknown }) {
  if (event.defaultPrevented || event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return false;
  return !(event.target as { closest?: (selector: string) => unknown } | null)?.closest?.("a");
}

function Tags({ row }: { row: QueueRow }) {
  const [label, tone] = STATUS[row.status] ?? [row.status, "neutral"];
  return (
    <div className="rq-tags">
      <Badge tone={tone}>{label}</Badge>
      {row.appeal && <Badge tone="warning">Appeal</Badge>}
      {row.held && <Badge tone="warning">On hold</Badge>}
      {row.notices > 0 && <Badge tone="warning">{row.notices === 1 ? "1 flag" : `${row.notices} flags`}</Badge>}
      {row.fraud && <Badge tone="accent">{row.fraud === "asked" ? "Fraud check asked" : "Fraud score"}</Badge>}
      {row.banned && <Badge tone="danger">Banned</Badge>}
      {row.claim && <Badge tone="accent">{row.claim.mine ? "You are reviewing" : `${row.claim.by ?? "Someone"} is reviewing`}</Badge>}
      {!row.connected && <Badge>Disconnected</Badge>}
    </div>
  );
}

export function QueueTable({ slug, show, rows, now, empty }: { slug: string; show: Show; rows: QueueRow[]; now: number; empty: string }) {
  const router = useRouter();
  if (!rows.length) return <EmptyState title={empty} />;
  const done = show === "done";
  const first = rows.some((row) => row.first_by);
  return (
    <div className="rq">
      <Table headers={["Submission", "Maker", "Status", ...(first ? ["First pass"] : []), done ? "Reviewed" : "Waiting"]}>
        {rows.map((row) => {
          const href = submissionHref(slug, row.id, show === "mine" ? undefined : show);
          return (
            <tr key={row.id} className="rq-row" onClick={(event: MouseEvent) => opensRow(event) && router.push(href)}>
              <td data-col="submission">
                <Link href={href} prefetch={false} className="rq-name">{row.title}</Link>
                <div className="rq-meta">
                  <span className="hc-mono">#{row.id}</span>
                  {row.round > 1 && <span>Round {row.round}</span>}
                </div>
              </td>
              <td data-col="who">{row.name ?? row.username}</td>
              <td data-col="status"><Tags row={row} /></td>
              {first && <td data-col="first">{row.first_by ?? <span className="hc-muted">-</span>}</td>}
              <td data-col="wait" className="whitespace-nowrap">
                <div className="font-semibold">{done ? date(row.updated_ms) : since(row.submitted_ms, now)}</div>
                <div className="hc-muted text-xs">{done && row.approved_secs !== null ? `${hours(row.approved_secs)} approved` : `${hours(row.claimed_secs)} claimed`}</div>
              </td>
            </tr>
          );
        })}
      </Table>
    </div>
  );
}

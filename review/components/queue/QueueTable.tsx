"use client";

// The queue's table; on a phone each row is a small block (styles/queue.css). Adapted from loadout's ReviewTable; see NOTICE.md.
import Link from "next/link";
import { useRouter } from "next/navigation";
import type { MouseEvent, ReactNode } from "react";
import { date, hours, since, who } from "@/lib/format";
import { submissionHref } from "@/lib/nav";
import type { RowInfo } from "@/lib/queueInfo";
import { OUTCOME, STATUS } from "@/lib/status";
import type { QueueRow, Show } from "@/lib/types";
import { Badge, EmptyState, Table } from "../ui";

/** A click on a link, or one that asks for a new tab, is the browser's to handle. */
export function opensRow(event: { defaultPrevented: boolean; button: number; ctrlKey: boolean; metaKey: boolean; shiftKey: boolean; altKey: boolean; target: unknown }) {
  if (event.defaultPrevented || event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return false;
  return !(event.target as { closest?: (selector: string) => unknown } | null)?.closest?.("a");
}

function Tags({ row, names }: { row: QueueRow; names?: Record<string, string> }) {
  const [label, tone] = STATUS[row.status] ?? [row.status, "neutral"];
  return (
    <div className="rq-tags">
      <Badge tone={tone}>{label}</Badge>
      {row.appeal && <Badge tone="warning">Appeal</Badge>}
      {row.held && <Badge tone="warning">On hold</Badge>}
      {row.notices > 0 && <Badge tone="warning">{row.notices === 1 ? "1 flag" : `${row.notices} flags`}</Badge>}
      {row.fraud && <Badge tone="accent">{row.fraud === "asked" ? "Fraud check asked" : "Fraud score"}</Badge>}
      {row.banned && <Badge tone="danger">Banned</Badge>}
      {row.claim && <Badge tone="accent">{row.claim.mine ? "You are reviewing" : `${row.claim.by ? who(row.claim.by, names) : "Someone"} is reviewing`}</Badge>}
      {!row.connected && <Badge>Disconnected</Badge>}
    </div>
  );
}

interface Column { head: string; cell: (row: QueueRow) => ReactNode }

/** The columns between "Maker" and the last one, and the last one, for each list. */
function columns(show: Show, info: Record<number, RowInfo>, names: Record<string, string> | undefined, now: number): { middle: Column[]; last: Column } {
  const status: Column = { head: "Status", cell: (row) => <Tags row={row} names={names} /> };
  const person = (username: string | null | undefined) => (username ? who(username, names) : "-");
  const two = (top: ReactNode, under?: ReactNode) => (
    <>
      <div className="font-semibold">{top}</div>
      {under && <div className="hc-muted text-xs">{under}</div>}
    </>
  );
  const decision = (head: string): Column => ({
    head,
    cell: (row) => {
      const found = info[row.id];
      const outcome = found?.outcome ? OUTCOME[found.outcome][0] : null;
      const secs = found?.outcome === "approved" && found.secs !== null ? ` ${hours(found.secs)}` : "";
      return two(person(found?.by ?? (head === "First pass" ? row.first_by : null)), outcome && `${outcome}${secs}`);
    },
  });
  const waiting: Column = { head: "Waiting", cell: (row) => two(since(row.submitted_ms, now), `${hours(row.claimed_secs)} claimed`) };

  if (show === "done") {
    return {
      middle: [status, { head: "Decided by", cell: (row) => two(person(info[row.id]?.by), date(info[row.id]?.at_ms ?? row.updated_ms)) }],
      last: { head: "Approved", cell: (row) => two(row.approved_secs === null ? "-" : hours(row.approved_secs), `of ${hours(row.claimed_secs)} claimed`) },
    };
  }
  if (show === "second_look") return { middle: [status, decision("First pass")], last: waiting };
  if (show === "appeal") {
    return {
      middle: [status, decision("Decided by")],
      last: { head: "Appealed", cell: (row) => two(info[row.id]?.appealed_ms ? since(info[row.id].appealed_ms!, now) : "-", `${hours(row.claimed_secs)} claimed`) },
    };
  }
  if (show === "ban_proposed") {
    return {
      middle: [
        { head: "Proposed by", cell: (row) => two(person(info[row.id]?.by), info[row.id] && (info[row.id].days ? `${info[row.id].days} days` : "No end")) },
        { head: "Reason", cell: (row) => <div className="rv-clip">{info[row.id]?.text || "-"}</div> },
      ],
      last: { head: "Proposed", cell: (row) => two(info[row.id]?.at_ms ? since(info[row.id].at_ms!, now) : "-", `${hours(row.claimed_secs)} claimed`) },
    };
  }
  if (show === "fraud") {
    const fraud: Column = {
      head: "Fraud",
      cell: (row) => {
        const found = info[row.id];
        if (!found?.at_ms) return two("Flagged by a check");
        const title = found.score === null ? `Asked by ${person(found.by)}` : `${found.score} of 100, ${person(found.by)}`;
        return two(title, <div className="rv-clip">{found.text}</div>);
      },
    };
    return { middle: [status, fraud], last: waiting };
  }
  return { middle: [status], last: waiting };
}

export function QueueTable({ slug, show, rows, info = {}, names, now, empty }: {
  slug: string;
  show: Show;
  rows: QueueRow[];
  info?: Record<number, RowInfo>;
  names?: Record<string, string>;
  now: number;
  empty: string;
}) {
  const router = useRouter();
  if (!rows.length) return <EmptyState title={empty} />;
  const { middle, last } = columns(show, info, names, now);
  return (
    <div className="rq">
      <Table headers={["Submission", "Maker", ...middle.map((c) => c.head), last.head]}>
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
              <td data-col="who">{row.name ?? `@${row.username}`}</td>
              {middle.map((column) => (
                <td key={column.head} data-col={column.head === "Status" ? "status" : "info"} data-label={column.head}>{column.cell(row)}</td>
              ))}
              <td data-col="wait" className="whitespace-nowrap">{last.cell(row)}</td>
            </tr>
          );
        })}
      </Table>
    </div>
  );
}

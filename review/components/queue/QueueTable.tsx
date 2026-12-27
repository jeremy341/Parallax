"use client";

// The queue's table; on a phone each row is a small block (styles/queue.css). Adapted from loadout's ReviewTable; see NOTICE.md.
import Link from "next/link";
import { useRouter } from "next/navigation";
import type { MouseEvent, ReactNode } from "react";
import { date, hours, since, who } from "@/lib/format";
import { submissionHref } from "@/lib/nav";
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
function columns(show: Show, names: Record<string, string> | undefined, now: number): { middle: Column[]; last: Column } {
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
      const found = row.decided;
      const secs = found?.outcome === "approved" && found.approved_secs !== null ? ` ${hours(found.approved_secs)}` : "";
      return two(person(found?.by ?? row.first_by), found && `${OUTCOME[found.outcome][0]}${secs}`);
    },
  });
  const waiting: Column = { head: "Waiting", cell: (row) => two(since(row.submitted_ms, now), `${hours(row.claimed_secs)} claimed`) };

  if (show === "done") {
    return {
      middle: [status, { head: "Decided by", cell: (row) => two(person(row.decided?.by), date(row.decided?.at_ms ?? row.updated_ms)) }],
      last: { head: "Approved", cell: (row) => two(row.approved_secs === null ? "-" : hours(row.approved_secs), `of ${hours(row.claimed_secs)} claimed`) },
    };
  }
  if (show === "second_look") return { middle: [status, decision("First pass")], last: waiting };
  if (show === "appeal") {
    return {
      middle: [status, decision("Decided by")],
      last: { head: "Appealed", cell: (row) => two(row.appealed_ms ? since(row.appealed_ms, now) : "-", `${hours(row.claimed_secs)} claimed`) },
    };
  }
  if (show === "ban_proposed") {
    return {
      middle: [
        { head: "Proposed by", cell: (row) => two(person(row.ban?.by), row.status === "withdrawn" && "Withdrawn by the program") },
        { head: "Message", cell: (row) => <div className="rv-clip">{row.ban?.message ?? "-"}</div> },
      ],
      last: waiting,
    };
  }
  if (show === "fraud") {
    const fraud: Column = {
      head: "Fraud",
      cell: (row) => {
        const scored = row.fraud_score !== null;
        const title = row.fraud === "asked" ? "Review asked" : scored ? `${row.fraud_score} of 100` : "Flagged by a check";
        const note = scored && <div className="rv-clip">{row.fraud === "asked" && `Last score ${row.fraud_score}. `}{row.fraud_note}</div>;
        return two(title, note);
      },
    };
    return { middle: [status, fraud], last: waiting };
  }
  return { middle: [status], last: waiting };
}

export function QueueTable({ slug, show, rows, names, now, empty }: {
  slug: string;
  show: Show;
  rows: QueueRow[];
  names?: Record<string, string>;
  now: number;
  empty: string;
}) {
  const router = useRouter();
  if (!rows.length) return <EmptyState title={empty} />;
  const { middle, last } = columns(show, names, now);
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

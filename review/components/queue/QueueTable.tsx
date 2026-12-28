"use client";

// The queue's table; on a phone each row is a small block (styles/queue.css). Adapted from loadout's ReviewTable; see NOTICE.md.
import Link from "next/link";
import { useRouter } from "next/navigation";
import type { MouseEvent, ReactNode } from "react";
import { date, hours, since, who } from "@/lib/format";
import { submissionHref } from "@/lib/nav";
import { OUTCOME, STATUS } from "@/lib/status";
import type { ListQuery, QueueRow, Show } from "@/lib/types";
import { Badge, EmptyState, Table } from "../ui";

/** A click on a link, or one that asks for a new tab, is the browser's to handle. */
export function opensRow(event: { defaultPrevented: boolean; button: number; ctrlKey: boolean; metaKey: boolean; shiftKey: boolean; altKey: boolean; target: unknown }) {
  if (event.defaultPrevented || event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return false;
  return !(event.target as { closest?: (selector: string) => unknown } | null)?.closest?.("a");
}

/** Nobody asked and nobody scored: a fixed rule flagged it, which is often harmless. */
const onlyFlagged = (row: QueueRow) => row.fraud === null && row.fraud_score === null;

function Tags({ row, names, calm }: { row: QueueRow; names?: Record<string, string>; calm?: boolean }) {
  const [label, tone] = STATUS[row.status] ?? [row.status, "neutral"];
  return (
    <div className="rq-tags">
      <Badge tone={tone}>{label}</Badge>
      {row.appeal && <Badge tone="warning">Appeal</Badge>}
      {row.held && <Badge tone="warning">On hold</Badge>}
      {row.notices > 0 && <Badge tone={calm ? "neutral" : "warning"}>{row.notices === 1 ? "1 flag" : `${row.notices} flags`}</Badge>}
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
  const status: Column = { head: "Status", cell: (row) => <Tags row={row} names={names} calm={show === "fraud" && onlyFlagged(row)} /> };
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
        {
          head: "Proposed by",
          cell: (row) => two(person(row.ban?.by), row.ban && `${date(row.ban.at_ms)}, ${row.ban.days ? `${row.ban.days} days` : "no end"}${row.status === "withdrawn" ? ", withdrawn by the program" : ""}`),
        },
        {
          head: "Message and note",
          cell: (row) => (
            <div className="rv-clip">
              {row.ban?.message ?? "-"}
              {row.ban?.note && <div className="hc-muted text-xs">Note: {row.ban.note}</div>}
            </div>
          ),
        },
      ],
      last: waiting,
    };
  }
  if (show === "fraud") {
    const fraud: Column = {
      head: "Fraud",
      cell: (row) => {
        if (onlyFlagged(row)) return <span className="hc-muted">A check flagged this. Often harmless.</span>;
        const asked = row.fraud === "asked";
        return (
          <>
            <div className="font-semibold">{asked ? `Review asked${row.fraud_ask?.by ? ` by ${who(row.fraud_ask.by, names)}` : ""}` : `${row.fraud_score} of 100`}</div>
            {asked && row.fraud_ask && <div className="rv-clip hc-muted text-xs">{row.fraud_ask.note}</div>}
            {row.fraud_score !== null && <div className="rv-clip hc-muted text-xs">{asked && `Last score ${row.fraud_score}. `}{row.fraud_note}</div>}
          </>
        );
      },
    };
    return { middle: [status, fraud], last: waiting };
  }
  return { middle: [status], last: waiting };
}

export function QueueTable({ slug, show, narrow, rows, names, now, empty }: {
  slug: string;
  show: Show;
  narrow: ListQuery;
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
          const href = submissionHref(slug, row.id, show, narrow);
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

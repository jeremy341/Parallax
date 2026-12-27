import { useState } from "react";
import { useLocation } from "../api";
import { duration } from "../format";
import { Button } from "../ui/Button";
import { PageHead } from "../ui/calm";
import { DataTable } from "../ui/DataTable";
import { problem, useGet, write } from "./api";
import { AppLink, appHref, Empty, go, listed, Loaded, Problem, StatusChip } from "./parts";
import { date, waited } from "./time";
import type { Queue as QueueData, QueueRow, Show } from "./types";

const root = "/app/review/";
const SHOWS: [Show, string][] = [["waiting", "Waiting"], ["second_look", "Second look"], ["appeal", "Appeals"], ["mine", "Mine"], ["done", "Done"]];
const EMPTY: Record<Show, [string, string]> = {
  waiting: ["Nothing is waiting", "New submissions show up here, oldest first."],
  second_look: ["No second looks waiting", "Decisions that need another reviewer show up here."],
  appeal: ["No appeals waiting", "Appeals show up here for someone who took no part in the decision."],
  mine: ["You have nothing open", "Press Review next to take the oldest free one."],
  done: ["Nothing decided yet", "Decided submissions show up here."],
};

export function Queue({ csrf, timezone }: { csrf: string; timezone: string }) {
  const location = useLocation(root);
  const query = new URL(location, "http://parallax.local").searchParams;
  const show = SHOWS.find(([id]) => id === query.get("show"))?.[0] ?? "waiting";
  const program = query.get("program") ?? "";
  const [load, reload] = useGet<QueueData>(`/api/app/review/queue?program=${encodeURIComponent(program)}&show=${show}`);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");

  const filtered = (next: { show?: Show; program?: string }) => {
    const chosen = { show, program, ...next };
    return appHref(root, location, { ...(chosen.show !== "waiting" ? { show: chosen.show } : {}), ...(chosen.program ? { program: chosen.program } : {}) });
  };

  async function reviewNext() {
    setBusy(true);
    setError("");
    setMessage("");
    try {
      const { id } = await write<{ id: number | null }>("/api/app/review/next", csrf, {
        ...(program ? { program } : {}), ...(show === "second_look" || show === "appeal" ? { show } : {}),
      });
      if (id === null) {
        setMessage("Nothing free to review here.");
        reload();
      } else go(appHref(root, location, { ...listed(location), submission: id }));
    } catch (failed) {
      setError(problem(failed));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Loaded load={load} retry={reload} back={appHref("/app/", location)}>{(data) => <>
      <PageHead title="Review" line={data.oldest_ms !== null ? `Oldest has waited ${waited(data.oldest_ms)}` : undefined}
        actions={<Button variant="primary" size="lg" disabled={busy} onClick={() => void reviewNext()}>{busy ? "Opening…" : "Review next"}</Button>} />
      <p role="status" className={message ? "text-dim" : "sr-only"}>{message}</p>
      <Problem>{error}</Problem>
      <div className="rf-filters">
        <div className="rf-scroll">
          <div className="ui-segmented" role="group" aria-label="Which submissions">
            {SHOWS.map(([id, label]) => (
              <button key={id} type="button" className="ui-segment" aria-pressed={show === id} onClick={() => go(filtered({ show: id }))}>
                {label}{id !== "done" && <span className="rf-count">{data.counts[id]}</span>}
              </button>
            ))}
          </div>
        </div>
        <label className="rf-inline">Program
          <select className="rf-input" value={program} onChange={(e) => go(filtered({ program: e.target.value }))}>
            <option value="">All programs</option>
            {data.programs.map((p) => <option key={p.slug} value={p.slug}>{p.name}</option>)}
          </select>
        </label>
      </div>
      {data.rows.length ? (
        <section className="ui-widget rf-table">
          <DataTable caption="Submissions">
            <thead><tr><th scope="col">Submission</th><th scope="col">Program</th><th scope="col" className="num">Claimed</th><th scope="col">Checks</th><th scope="col">Sent</th><th scope="col">State</th></tr></thead>
            <tbody>{data.rows.map((row) => (
              <tr key={row.id}>
                <th scope="row">
                  <AppLink href={appHref(root, location, { ...listed(location), submission: row.id })}>{row.title}</AppLink>
                  <span className="ui-caption block">{row.name ?? row.username} · @{row.username}{row.round > 1 ? ` · round ${row.round}` : ""}</span>
                </th>
                <td>{row.program.name}</td>
                <td className="num">{duration(row.claimed_secs)}</td>
                <td><Checks row={row} /></td>
                <td className="whitespace-nowrap">{date(row.submitted_ms, timezone)}</td>
                <td><State row={row} /></td>
              </tr>
            ))}</tbody>
          </DataTable>
        </section>
      ) : <Empty title={EMPTY[show][0]} text={EMPTY[show][1]} />}
    </>}</Loaded>
  );
}

function Checks({ row }: { row: QueueRow }) {
  if (!row.notices && !row.infos) return <span className="text-dim">Nothing found</span>;
  return (
    <span className="whitespace-nowrap">
      {row.notices > 0 && <span className="rf-level" data-level="notice">{row.notices} to look at</span>}{" "}
      {row.infos > 0 && <span className="rf-level" data-level="info">{row.infos} {row.infos === 1 ? "note" : "notes"}</span>}
    </span>
  );
}

function State({ row }: { row: QueueRow }) {
  return <>
    <StatusChip status={row.appeal ? "waiting" : row.status} label={row.appeal ? "Appeal" : row.status === "second_look" ? "Second look" : row.status === "waiting" ? "Waiting" : undefined} />
    {row.claim && <span className="ui-caption mt-1 block">{row.claim.mine ? "You have it" : `${row.claim.by} has it`}</span>}
  </>;
}

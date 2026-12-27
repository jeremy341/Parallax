import { useEffect, useRef, useState, type FormEvent } from "react";
import { duration } from "../format";
import { Button } from "../ui/Button";
import { PageHead } from "../ui/calm";
import { DataTable } from "../ui/DataTable";
import { programPath, read, useGet, write } from "./api";
import { isTyping, keyAction, nextList, routeHref, SHOWS, whyNothing, type Route } from "./logic";
import { AppLink, Empty, go, Loaded, Problem, StatusChip } from "./parts";
import { KeysDialog } from "./KeysDialog";
import { date, localZone as zone, waited } from "./time";
import type { Program, Queue as QueueData, QueueRow, Show } from "./types";
import { useAction } from "./useAction";

const EMPTY: Record<Show, [string, string]> = {
  waiting: ["Nothing is waiting", "New submissions show up here, oldest first."],
  second_look: ["No second looks waiting", "Decisions that need another reviewer show up here."],
  appeal: ["No appeals waiting", "Appeals show up here for someone who took no part in the decision."],
  mine: ["You have nothing open", "Press Review next to take the oldest free one."],
  done: ["Nothing here", "Decided submissions show up here."],
};

export function Queue({ program, csrf, location, route }: { program: Program; csrf: string; location: string; route: Route }) {
  const show = route.show;
  const q = show === "done" ? route.q : "";
  const path = programPath(program.slug);
  const [load, reload] = useGet<QueueData>(`${path}/queue?show=${show}${q ? `&q=${encodeURIComponent(q)}` : ""}`);
  // While a new search loads, the old answer stays up, so the search field keeps the focus.
  const last = useRef<{ show: Show; data: QueueData }>(null);
  if (load.state === "ready") last.current = { show, data: load.data };
  const shown = load.state === "loading" && last.current?.show === show ? { state: "ready" as const, data: last.current.data } : load;
  const { busy, error, run } = useAction();
  const [message, setMessage] = useState("");
  const help = useRef<HTMLDialogElement>(null);
  const to = (next: Partial<Route>) => ({ program: program.slug, show, ...next });

  const reviewNext = () => void run(async () => {
    setMessage("");
    const list = nextList(show);
    const { id } = await write<{ id: number | null }>(`${path}/next`, csrf, list === "waiting" ? {} : { show: list });
    if (id !== null) return go(routeHref(location, to({ view: "submission", id })));
    setMessage(whyNothing(list, (await read<QueueData>(`${path}/queue?show=${list}`)).rows));
    reload();
  });

  const keys = useRef<(event: KeyboardEvent) => void>(() => {});
  keys.current = (event) => {
    if (document.querySelector("dialog[open]")) return;
    const action = keyAction(event, isTyping(event.target));
    if (action === "next") reviewNext();
    else if (action === "keys") help.current?.showModal();
    else return;
    event.preventDefault();
  };
  useEffect(() => {
    const listen = (event: KeyboardEvent) => keys.current(event);
    window.addEventListener("keydown", listen);
    return () => window.removeEventListener("keydown", listen);
  }, []);

  return (
    <Loaded load={shown} retry={reload}>{(data) => <>
      <PageHead title="Queue" line={data.oldest_ms !== null ? `Oldest has waited ${waited(data.oldest_ms)}` : undefined}
        actions={<Button variant="primary" size="lg" disabled={busy} onClick={reviewNext}>{busy ? "Opening…" : "Review next"} <kbd className="rf-hide-narrow" aria-hidden="true">n</kbd></Button>} />
      <p role="status" className={message ? "text-dim" : "sr-only"}>{message}</p>
      <Problem>{error}</Problem>
      <div className="rf-filters">
        <nav className="ui-segmented rf-shows" aria-label="Which submissions">
          {SHOWS.map(([id, label]) => (
            <AppLink key={id} className="ui-segment" location={location} to={to({ show: id })} current={show === id}>
              {label}{id !== "done" && <span className="rf-count">{data.counts[id]}</span>}
            </AppLink>
          ))}
        </nav>
        {show === "done" && <Search q={q} search={(text) => go(routeHref(location, to({ q: text })))} />}
      </div>
      {data.rows.length ? (
        <section className="ui-widget rf-table">
          <DataTable caption="Submissions">
            <thead><tr><th scope="col">Submission</th><th scope="col">Sent</th><th scope="col" className="num">Claimed</th>{show === "done" && <th scope="col" className="num">Approved</th>}<th scope="col">Checks</th><th scope="col">State</th></tr></thead>
            <tbody>{data.rows.map((row) => (
              <tr key={row.id}>
                <th scope="row">
                  <AppLink location={location} to={to({ view: "submission", id: row.id })}>{row.title}</AppLink>
                  <span className="ui-caption block">{row.name ?? row.username} · id {row.external_id}{row.round > 1 ? ` · round ${row.round}` : ""}</span>
                </th>
                <td className="whitespace-nowrap">{date(row.submitted_ms, zone)}</td>
                <td className="num">{duration(row.claimed_secs)}</td>
                {show === "done" && <td className="num">{row.approved_secs === null ? "–" : duration(row.approved_secs)}</td>}
                <td><Checks row={row} /></td>
                <td><State row={row} /></td>
              </tr>
            ))}</tbody>
          </DataTable>
        </section>
      ) : (
        <Empty title={q ? "Nothing found" : EMPTY[show][0]} text={q ? "Search looks at the title, username and your program's own id." : EMPTY[show][1]}>
          {!q && program.role === "reviewer" && <a className="ui-link" href="/docs/reviewing/">How to review</a>}
        </Empty>
      )}
      <KeysDialog ref={help} />
    </>}</Loaded>
  );
}

function Search({ q, search }: { q: string; search: (q: string) => void }) {
  const [text, setText] = useState(q);
  useEffect(() => setText(q), [q]);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    search(text.trim());
  };
  return (
    <form className="rf-search" role="search" onSubmit={submit}>
      <input className="rf-input" name="q" type="search" maxLength={120} aria-label="Search decided submissions" placeholder="Title, username or id" value={text} onChange={(e) => setText(e.target.value)} />
      <Button type="submit">Search</Button>
    </form>
  );
}

function Checks({ row }: { row: QueueRow }) {
  if (!row.connected) return <span className="text-dim">Closed</span>;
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
    <StatusChip status={row.appeal ? "waiting" : row.status} label={row.appeal ? "Appeal" : undefined} />
    {!row.connected && <span className="ui-caption mt-1 block">Participant removed the app</span>}
    {row.claim && <span className="ui-caption mt-1 block">{row.claim.mine ? "You have it" : `${row.claim.by} has it`}</span>}
  </>;
}

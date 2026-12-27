// One submission on one screen: the record on the left, the decision on the right.
import { useCallback, useEffect, useRef, useState } from "react";
import { useLocation } from "../api";
import { Button } from "../ui/Button";
import { Icon } from "../ui/icons";
import { problem, read, Refused, useGet, write } from "./api";
import { CheckList } from "./CheckList";
import { DecisionPanel, type PanelActions } from "./DecisionPanel";
import { Commits, Days, History, Notes, Others, Overview } from "./Evidence";
import { forget, useKept } from "./kept";
import { approvableSecs, decisionBody, emptyDraft, missing, OUTCOMES, type Draft } from "./logic";
import { appHref, go, listed, Loaded, Outside, StatusChip } from "./parts";
import { Proof } from "./Proof";
import { date, range } from "./time";
import type { Queue, Workspace as Data } from "./types";

const root = "/app/review/";
const RENEW_MS = 4 * 60_000;
const RECENT_MS = 10 * 60_000;

export function Workspace({ id, csrf, account }: { id: number; csrf: string; account: string }) {
  const location = useLocation(root);
  const [load, reload] = useGet<Data>(`/api/app/review/submissions/${id}`);
  return <Loaded load={load} retry={reload} back={appHref(root, location, listed(location))}>{(w) => <Screen key={w.round} w={w} csrf={csrf} account={account} location={location} reload={reload} />}</Loaded>;
}

/** The server's "next" hands back the one already held, so when it does, the queue is asked instead. */
async function claimAnother(w: Data, csrf: string, { show, program }: Record<string, string>): Promise<number | null> {
  const list = show === "second_look" || show === "appeal" ? show : undefined;
  const { id } = await write<{ id: number | null }>("/api/app/review/next", csrf, { ...(program ? { program } : {}), ...(list ? { show: list } : {}) });
  if (id !== null && id !== w.id) return id;
  // It claimed the one being left, which was nobody's: let it go again.
  if (id === w.id && !w.claim?.mine) await write(`/api/app/review/submissions/${w.id}/release`, csrf).catch(() => {});
  const queue = await read<Queue>(`/api/app/review/queue?show=${list ?? "waiting"}&program=${encodeURIComponent(program ?? "")}`);
  for (const row of queue.rows.filter((r) => r.id !== w.id && !r.claim).slice(0, 3)) {
    try {
      await write(`/api/app/review/submissions/${row.id}/claim`, csrf);
      return row.id;
    } catch (failed) {
      if (!(failed instanceof Refused) || failed.status !== 409) throw failed;
    }
  }
  return null;
}

function Screen({ w, csrf, account, location, reload }: { w: Data; csrf: string; account: string; location: string; reload: () => void }) {
  // By round, not version: running the checks again keeps what was typed, a new submission starts afresh.
  const kept = `review.${account}.${w.id}`;
  const [draft, setDraft] = useKept<Draft>(`${kept}.${w.round}`, emptyDraft());
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  /** The page is behind the server: a message and a button to load it again. */
  const [stale, setStale] = useState("");
  const [message, setMessage] = useState("");
  const help = useRef<HTMLDialogElement>(null);
  const page = useRef<HTMLDivElement>(null);
  const path = `/api/app/review/submissions/${w.id}`;
  const mine = w.claim?.mine === true;
  const queue = appHref(root, location, listed(location));

  const set = useCallback((patch: Partial<Draft>) => {
    setDraft((d) => ({ ...d, ...patch }));
    setConfirming(false);
  }, [setDraft]);

  async function run(action: () => Promise<unknown>) {
    if (busy) return;
    setBusy(true);
    setError("");
    setStale("");
    setMessage("");
    try {
      await action();
    } catch (failed) {
      if (failed instanceof Refused && failed.status === 409) {
        setStale(failed.by ? `${failed.by} is reviewing this now.` : failed.message);
        setConfirming(false);
      } else setError(problem(failed));
    } finally {
      setBusy(false);
    }
  }

  const start = (takeOver: boolean) => void run(async () => {
    await write(`${path}/claim`, csrf, takeOver ? { take_over: true } : {});
    reload();
  });
  // Only after sending, or when asked to: leaving the page keeps what was typed.
  const drop = () => {
    setDraft(emptyDraft());
    setConfirming(false);
    forget(kept);
  };
  const release = () => void run(async () => {
    await write(`${path}/release`, csrf);
    setConfirming(false);
    reload();
  });
  const leave = () => void run(async () => {
    if (mine) await write(`${path}/release`, csrf).catch(() => {});
    go(queue);
  });
  const next = () => void run(async () => {
    const id = await claimAnother(w, csrf, listed(location));
    if (id === null) return setMessage("Nothing else is free to review.");
    if (mine) await write(`${path}/release`, csrf).catch(() => {});
    go(appHref(root, location, { ...listed(location), submission: id }));
  });
  const decidable = mine && w.can.decide && w.status !== "second_look";
  const most = approvableSecs(w.claimed_secs, w.counted_secs, w.stretches, draft.cuts, w.stretches_more);
  const send = () => void run(async () => {
    if (!draft.outcome || missing(draft, w.claimed_secs, most).length) return;
    // A check can be gone since it was ticked, if the checks ran again.
    const checks = draft.checks.filter((id) => w.checks.some((c) => c.id === id));
    await write(`${path}/decision`, csrf, { ...decisionBody({ ...draft, checks, outcome: draft.outcome }, w.claimed_secs, most), version: w.version });
    drop();
    reload();
  });
  const second = (agree: boolean, note: string) => void run(async () => {
    await write(`${path}/second`, csrf, { agree, note, version: w.version });
    forget(kept);
    reload();
  });
  const actions: PanelActions = { set, setConfirming, start, release, send, second, next, discard: drop };

  // Renew the claim while the page is visible and was used lately.
  useEffect(() => {
    if (!mine) return;
    let used = Date.now();
    const touch = () => { used = Date.now(); };
    const events = ["pointerdown", "pointermove", "keydown", "scroll"] as const;
    for (const e of events) window.addEventListener(e, touch, { passive: true, capture: true });
    const timer = window.setInterval(() => {
      if (document.visibilityState !== "visible" || Date.now() - used > RECENT_MS) return;
      write(`${path}/claim`, csrf).catch((failed) => {
        if (failed instanceof Refused && failed.status === 409) setStale(failed.by ? `${failed.by} has taken this over.` : failed.message);
      });
    }, RENEW_MS);
    return () => {
      window.clearInterval(timer);
      for (const e of events) window.removeEventListener(e, touch, { capture: true });
    };
  }, [mine, path, csrf]);

  const keys = useRef<(event: KeyboardEvent) => void>(() => {});
  keys.current = (event) => {
    if (document.querySelector("dialog[open]")) return;
    const target = event.target as HTMLElement;
    if ((event.ctrlKey || event.metaKey) && event.key === "Enter") {
      if (!target.closest(".wsp-side")) return;
      event.preventDefault();
      if (!decidable) return;
      if (!missing(draft, w.claimed_secs, most).length) setConfirming(true);
      else page.current?.querySelector(".rf-missing")?.scrollIntoView({ block: "center" });
      return;
    }
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    if (target.closest("textarea, select, [contenteditable], input:not([type=radio]):not([type=checkbox])")) return;
    const outcome = OUTCOMES[Number(event.key) - 1]?.[0];
    if (outcome && decidable) set({ outcome });
    else if (event.key === "j" || event.key === "k") {
      const checks = [...(page.current?.querySelectorAll<HTMLElement>("[data-check]") ?? [])];
      const at = checks.indexOf(document.activeElement as HTMLElement);
      const to = checks[at < 0 ? 0 : Math.max(0, Math.min(checks.length - 1, at + (event.key === "j" ? 1 : -1)))];
      to?.focus();
      to?.scrollIntoView({ block: "nearest" });
    } else if (event.key === "n") next();
    else if (event.key === "d") {
      const panel = page.current?.querySelector<HTMLElement>(".wsp-side");
      panel?.focus({ preventScroll: true });
      panel?.scrollIntoView({ block: "nearest" });
    } else if (event.key === "x") {
      // The stretch in focus, else the open check's next one that is still in.
      const at = document.activeElement;
      const open = at?.closest(".rf-checks details[open]") ?? page.current?.querySelector(".rf-checks details[open]");
      (at?.closest(".rf-check-body li")?.querySelector<HTMLButtonElement>("[data-cut]")
        ?? open?.querySelector<HTMLButtonElement>('[data-cut="in"]') ?? open?.querySelector<HTMLButtonElement>("[data-cut]"))?.click();
    }
    else if (event.key === "c" && !mine && !w.claim && w.can.claim) start(false);
    else if (event.key === "?") help.current?.showModal();
    else return;
    event.preventDefault();
  };
  useEffect(() => {
    const listen = (event: KeyboardEvent) => { if (!event.repeat) keys.current(event); };
    window.addEventListener("keydown", listen);
    return () => window.removeEventListener("keydown", listen);
  }, []);

  const isCut = (start: number, end: number) => draft.cuts.some((c) => c.start_ms === start && c.end_ms === end);
  const toggleCut = (start: number, end: number) =>
    set({ cuts: isCut(start, end) ? draft.cuts.filter((c) => !(c.start_ms === start && c.end_ms === end)) : [...draft.cuts, { start_ms: start, end_ms: end, reason: "time_not_shown" }] });
  const person = w.person;

  return (
    <div className="wsp" ref={page}>
      <header className="wsp-head">
        <div className="wsp-bar">
          <Button variant="ghost" onClick={leave}><Icon name="left" />Queue</Button>
          <span className="wsp-bar-end">
            <Button variant="ghost" className="wsp-keys" onClick={() => help.current?.showModal()}>Keys <kbd aria-hidden="true">?</kbd></Button>
            <Button disabled={busy} onClick={next}>Next</Button>
          </span>
        </div>
        <div className="page-head">
          <div className="min-w-0">
            <p className="page-head-line">{w.program.name} · sent {date(w.submitted_ms, person.timezone)}{w.round > 1 && ` · round ${w.round}`}</p>
            <h1 className="ui-page-title">{w.title}</h1>
          </div>
          <StatusChip status={w.appeal ? "waiting" : w.status} label={w.appeal ? "Appeal" : w.status === "second_look" ? "Second look" : w.status === "waiting" ? "Waiting" : undefined} />
        </div>
        <p className="wsp-meta">
          <span><strong>{person.name ?? person.username}</strong> @{person.username}{person.trust && person.trust !== "unscored" && ` · trust: ${person.trust}`} · joined {date(person.joined_ms, person.timezone)} {new Date(person.joined_ms).getFullYear()}
            {person.site_reviewer_link && <> · <a className="ui-link" href={appHref(root, location, { person: person.username })}>Account review</a></>}
          </span>
          <span><Outside url={w.repo_url}>Repository</Outside><Outside url={w.demo_url}>Demo</Outside></span>
          <span className="text-dim">{w.claim ? (w.claim.mine ? "You are reviewing this" : `${w.claim.by} is reviewing this`) : "Nobody has this yet"}</span>
        </p>
      </header>

      {stale && (
        <div className="rf-banner" role="alert">
          <p>{stale} What you typed is kept.</p>
          <Button variant="primary" onClick={() => { setStale(""); reload(); }}>Load it again</Button>
          <Button onClick={next}>Next submission</Button>
        </div>
      )}
      <p role="status" className={message ? "text-dim" : "sr-only"}>{message}</p>

      <div className="wsp-grid">
        <div className="wsp-main">
          <Overview w={w} />
          <section className="ui-widget" aria-labelledby="checks-title">
            <div className="ui-widget-head">
              <h2 id="checks-title" className="ui-widget-title">What the checks found</h2>
              <p className="ui-widget-hint">A check decides nothing by itself</p>
            </div>
            {w.checks.length ? <CheckList checks={w.checks} timezone={person.timezone} levels action={decidable ? (e) => {
              if (e.start_ms === null || e.end_ms === null || e.end_ms <= e.start_ms) return null;
              const { start_ms, end_ms } = e;
              const out = isCut(start_ms, end_ms);
              const words = out ? "Put it back" : "Leave this stretch out";
              return <Button size="sm" data-cut={out ? "out" : "in"} aria-label={`${words}, ${range(start_ms, end_ms, person.timezone)}`} onClick={() => toggleCut(start_ms, end_ms)}>{words}</Button>;
            } : undefined} /> : <p className="text-dim">{w.checked_ms === null ? "The checks have not run yet." : "Nothing to look at."}</p>}
            {w.clear.length > 0 && (
              <details className="disclosure">
                <summary>Checked, nothing found ({w.clear.length})</summary>
                <div><ul className="rf-bullets">{w.clear.map((c) => <li key={c.id}>{c.title}</li>)}</ul></div>
              </details>
            )}
          </section>
          <section className="ui-widget" aria-labelledby="about-title">
            <h2 id="about-title" className="ui-widget-title">What they made</h2>
            <p className="rf-pre">{w.description}</p>
            <p className="ui-caption">Projects: {w.projects.join(", ")}<br />Repository: {w.repo_url}<br />Demo: {w.demo_url}</p>
          </section>
          <Days w={w} cut={isCut} onCut={decidable ? toggleCut : undefined} />
          <Proof w={w} csrf={csrf} timezone={person.timezone} reload={reload} />
          <Commits w={w} />
          <Others w={w} location={location} />
          <Notes w={w} csrf={csrf} reload={reload} />
          <History w={w} csrf={csrf} reload={reload} />
          <p className="ui-caption">Opening a submission and its pictures is recorded in the person's account activity.</p>
        </div>
        <aside className="wsp-side ui-scroll" aria-label="Decision" tabIndex={-1}>
          <DecisionPanel w={w} keep={`${kept}.${w.round}`} draft={draft} confirming={confirming} busy={busy} error={error} act={actions} />
        </aside>
      </div>

      <dialog ref={help} className="rf-dialog" aria-labelledby="keys-title">
        <h2 id="keys-title" className="ui-widget-title">Keys</h2>
        <dl className="rf-keys">
          {[["j / k", "Next or previous check"], ["1 2 3", "Approve, ask for changes, do not accept"], ["c", "Start reviewing"], ["n", "Next submission"], ["d", "Go to the decision"], ["x", "Leave out, or put back, a stretch of the open check"], ["Ctrl + Enter", "Ask to confirm, from the decision panel"], ["?", "This list"]].map(([key, what]) => (
            <div key={key}><dt><kbd>{key}</kbd></dt><dd>{what}</dd></div>
          ))}
        </dl>
        <p className="rf-actions"><Button onClick={() => help.current?.close()}>Close</Button></p>
      </dialog>
    </div>
  );
}

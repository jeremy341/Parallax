// One submission on one screen: the record on the left, the decision on the right.
import { useCallback, useEffect, useRef, useState } from "react";
import { Button } from "../ui/Button";
import { Icon } from "../ui/icons";
import { problem, programPath, read, Refused, useGet, write } from "./api";
import { CheckList } from "./CheckList";
import { DecisionPanel, type PanelActions } from "./DecisionPanel";
import { Commits, Days, History, Notes, Others, Overview } from "./Evidence";
import { forget, useKept } from "./kept";
import { KeysDialog } from "./KeysDialog";
import { approvableSecs, canLeaveOut, decisionBody, emptyDraft, isTyping, keyAction, missing, nextList, routeHref, whyNothing, type Draft, type Route } from "./logic";
import { go, Loaded, Outside, StatusChip } from "./parts";
import { Proof } from "./Proof";
import { date, localZone, range } from "./time";
import type { Program, Queue, Workspace as Data } from "./types";

const RENEW_MS = 4 * 60_000;
const RECENT_MS = 10 * 60_000;

interface Context { program: Program; csrf: string; account: string; location: string; route: Route }

export function Workspace({ id, ...context }: Context & { id: number }) {
  const [load, reload] = useGet<Data>(`${programPath(context.program.slug)}/submissions/${id}`);
  // Why the page was loaded again. Kept here, so it survives a new round.
  const [stale, setStale] = useState("");
  return <Loaded load={load} retry={reload}>{(w) => <Screen key={w.round} w={w} reload={reload} stale={stale} setStale={setStale} {...context} />}</Loaded>;
}

/**
 * The server's "next" may hand back the one already held, so when it does, the queue is asked instead. Answers the id
 * now held, or why there is none.
 */
async function claimAnother(w: Data, csrf: string, path: string, show: Route["show"]): Promise<number | string> {
  const list = nextList(show);
  const { id } = await write<{ id: number | null }>(`${path}/next`, csrf, list === "waiting" ? {} : { show: list });
  if (id !== null && id !== w.id) return id;
  // It claimed the one being left, which was nobody's: let it go again.
  if (id === w.id && !w.claim?.mine) await write(`${path}/submissions/${w.id}/release`, csrf).catch(() => {});
  const queue = await read<Queue>(`${path}/queue?show=${list}`);
  const others = queue.rows.filter((r) => r.id !== w.id);
  for (const row of others.filter((r) => !r.claim).slice(0, 3)) {
    try {
      await write(`${path}/submissions/${row.id}/claim`, csrf);
      return row.id;
    } catch (failed) {
      if (!(failed instanceof Refused) || failed.status !== 409) throw failed;
    }
  }
  return others.length ? whyNothing(list, others) : "Nothing else is free to review.";
}

type ScreenProps = Context & { w: Data; reload: () => void; stale: string; setStale: (why: string) => void };

function Screen({ w, program, csrf, account, location, route, reload, stale, setStale }: ScreenProps) {
  // By round, not version: running the checks again keeps what was typed, a new submission starts afresh.
  const kept = `review.${account}.${program.slug}.${w.id}`;
  const [draft, setDraft] = useKept<Draft>(`${kept}.${w.round}`, emptyDraft());
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [message, setMessage] = useState("");
  const help = useRef<HTMLDialogElement>(null);
  const page = useRef<HTMLDivElement>(null);
  const base = programPath(program.slug);
  const path = `${base}/submissions/${w.id}`;
  const mine = w.claim?.mine === true;
  const queue = routeHref(location, { program: program.slug, show: route.show });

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
        reload();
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
    const id = await claimAnother(w, csrf, base, route.show);
    if (typeof id === "string") return setMessage(id);
    if (mine) await write(`${path}/release`, csrf).catch(() => {});
    go(routeHref(location, { program: program.slug, view: "submission", show: route.show, id }));
  });
  const decidable = mine && w.can.decide && w.status !== "second_look";
  const most = approvableSecs(w.claimed_secs, w.counted_secs, w.stretches, draft.cuts, w.stretches_more);
  const send = () => void run(async () => {
    if (!draft.outcome || missing(draft, w.claimed_secs, most, w.connected).length) return;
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
        if (!(failed instanceof Refused) || failed.status !== 409) return;
        setStale(failed.by ? `${failed.by} has taken this over.` : failed.message);
        setConfirming(false);
        reload();
      });
    }, RENEW_MS);
    return () => {
      window.clearInterval(timer);
      for (const e of events) window.removeEventListener(e, touch, { capture: true });
    };
  }, [mine, path, csrf, reload, setStale]);

  const keys = useRef<(event: KeyboardEvent) => void>(() => {});
  keys.current = (event) => {
    if (document.querySelector("dialog[open]")) return;
    const action = keyAction(event, isTyping(event.target));
    if (action === null) return;
    if (action === "confirm") {
      if (!decidable) return;
      if (!missing(draft, w.claimed_secs, most, w.connected).length) setConfirming(true);
      else page.current?.querySelector(".rf-missing")?.scrollIntoView({ block: "center" });
    } else if (action === "approved" || action === "changes" || action === "rejected") {
      if (!decidable || (action === "approved" && !w.connected)) return;
      set({ outcome: action });
    } else if (action === "check-next" || action === "check-back") {
      const checks = [...(page.current?.querySelectorAll<HTMLElement>("[data-check]") ?? [])];
      const at = checks.indexOf(document.activeElement as HTMLElement);
      const to = checks[at < 0 ? 0 : Math.max(0, Math.min(checks.length - 1, at + (action === "check-next" ? 1 : -1)))];
      to?.focus();
      to?.scrollIntoView({ block: "nearest" });
    } else if (action === "next") next();
    else if (action === "decision") {
      const panel = page.current?.querySelector<HTMLElement>(".wsp-side");
      panel?.focus({ preventScroll: true });
      panel?.scrollIntoView({ block: "nearest" });
    } else if (action === "cut") {
      // The stretch in focus, else the open check's next one that is still in.
      const at = document.activeElement;
      const open = at?.closest(".rf-checks details[open]") ?? page.current?.querySelector(".rf-checks details[open]");
      (at?.closest(".rf-check-body li")?.querySelector<HTMLButtonElement>("[data-cut]")
        ?? open?.querySelector<HTMLButtonElement>('[data-cut="in"]') ?? open?.querySelector<HTMLButtonElement>("[data-cut]"))?.click();
    } else if (action === "start") {
      if (mine || w.claim || !w.can.claim) return;
      start(false);
    } else help.current?.showModal();
    event.preventDefault();
  };
  useEffect(() => {
    const listen = (event: KeyboardEvent) => keys.current(event);
    window.addEventListener("keydown", listen);
    return () => window.removeEventListener("keydown", listen);
  }, []);

  const isCut = (start: number, end: number) => draft.cuts.some((c) => c.start_ms === start && c.end_ms === end);
  const toggleCut = (start: number, end: number) =>
    set({ cuts: isCut(start, end) ? draft.cuts.filter((c) => !(c.start_ms === start && c.end_ms === end)) : [...draft.cuts, { start_ms: start, end_ms: end, reason: "time_not_shown" }] });
  const person = w.person;
  const zone = person.timezone ?? localZone;

  return (
    <div className="wsp" ref={page}>
      <header className="wsp-head">
        <div className="wsp-bar">
          <Button variant="ghost" onClick={leave}><Icon name="left" />Queue</Button>
          <span className="wsp-bar-end">
            <Button variant="ghost" className="rf-hide-narrow" onClick={() => help.current?.showModal()}>Keys <kbd aria-hidden="true">?</kbd></Button>
            <Button disabled={busy} onClick={next}>Next <kbd className="rf-hide-narrow" aria-hidden="true">n</kbd></Button>
          </span>
        </div>
        <div className="page-head">
          <div className="min-w-0">
            <p className="page-head-line">id {w.external_id} · sent {date(w.submitted_ms, zone)}{w.round > 1 && ` · round ${w.round}`}</p>
            <h1 className="ui-page-title">{w.title}</h1>
          </div>
          <StatusChip status={w.appeal ? "waiting" : w.status} label={w.appeal ? "Appeal" : undefined} />
        </div>
        <p className="wsp-meta">
          <span><strong>{person.name ?? person.username}</strong> @{person.username}{person.joined_ms !== null && ` · joined ${date(person.joined_ms, zone)} ${new Date(person.joined_ms).getFullYear()}`}</span>
          <span><Outside url={w.repo_url}>Repository</Outside><Outside url={w.demo_url}>Demo</Outside></span>
          <span className="text-dim">{w.claim ? (w.claim.mine ? "You are reviewing this" : `${w.claim.by} is reviewing this`) : "Nobody has this yet"}</span>
        </p>
      </header>

      {!w.connected && <div className="rf-banner" role="note"><p>The participant removed this program. Their times, commits and pictures are closed. It can't be approved.</p></div>}

      {stale && (
        <div className="rf-banner" role="alert">
          <p>{stale} The page has been loaded again. What you typed is kept.</p>
          <Button onClick={next}>Next submission</Button>
        </div>
      )}
      <p role="status" className={message ? "text-dim" : "sr-only"}>{message}</p>

      <div className="wsp-grid">
        <div className="wsp-main">
          <Overview w={w} />
          {w.connected && <section className="ui-widget" aria-labelledby="checks-title">
            <div className="ui-widget-head">
              <h2 id="checks-title" className="ui-widget-title">What the checks found</h2>
              <p className="ui-widget-hint">A check decides nothing by itself. Times are in {zone}</p>
            </div>
            {w.checks.length ? <CheckList checks={w.checks} timezone={zone} levels action={decidable ? (e, check) => {
              if (!canLeaveOut(check.id) || e.start_ms === null || e.end_ms === null || e.end_ms <= e.start_ms) return null;
              const { start_ms, end_ms } = e;
              const out = isCut(start_ms, end_ms);
              const words = out ? "Put it back" : "Leave this stretch out";
              return <Button size="sm" data-cut={out ? "out" : "in"} aria-label={`${words}, ${range(start_ms, end_ms, zone)}`} onClick={() => toggleCut(start_ms, end_ms)}>{words}</Button>;
            } : undefined} /> : <p className="text-dim">{w.checked_ms === null ? "The checks have not run yet." : "Nothing to look at."}</p>}
            {w.clear.length > 0 && (
              <details className="disclosure">
                <summary>Checked, nothing found ({w.clear.length})</summary>
                <div><ul className="rf-bullets">{w.clear.map((c) => <li key={c.id}>{c.title}</li>)}</ul></div>
              </details>
            )}
          </section>}
          <section className="ui-widget" aria-labelledby="about-title">
            <h2 id="about-title" className="ui-widget-title">What they made</h2>
            <p className="rf-pre">{w.description}</p>
            <p className="ui-caption rf-break">Projects: {w.projects.join(", ")}<br />Repository: {w.repo_url}<br />Demo: {w.demo_url}</p>
          </section>
          {w.connected && <>
            <Days w={w} cut={isCut} onCut={decidable ? toggleCut : undefined} />
            <Proof w={w} csrf={csrf} timezone={zone} reload={reload} />
            <Commits w={w} />
            <Others w={w} program={program.slug} location={location} />
          </>}
          <Notes w={w} csrf={csrf} reload={reload} />
          <History w={w} csrf={csrf} reload={reload} />
          <p className="ui-caption">Opening a submission and its pictures is recorded in the person's account activity.</p>
        </div>
        <aside className="wsp-side ui-scroll" aria-label="Decision" tabIndex={-1}>
          <DecisionPanel w={w} keep={`${kept}.${w.round}`} draft={draft} confirming={confirming} busy={busy} error={error} act={actions} />
        </aside>
      </div>

      <KeysDialog ref={help} />
    </div>
  );
}

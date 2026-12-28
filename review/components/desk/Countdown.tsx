"use client";

// Five seconds to take a verdict back, drawn under the decision panel so it shows whichever tab is open. Nothing is
// sent without the reviewer seeing it: leaving asks first, and closing the tab is warned about.
// Adapted from loadout's ReviewVerdictBar; see NOTICE.md.
import { useEffect, useRef, useState } from "react";
import { leaves } from "@/lib/desk/keys";
import { Button } from "../ui";
import { useDesk, type Pending } from "./DeskState";

const UNDO_SECONDS = 5;
const NOT_SENT = "Your decision was not sent. Your draft is kept.";

export function Countdown() {
  const { pending } = useDesk();
  return (
    <>
      {/* Said once, not on every tick. */}
      <p role="status" className="sr-only">{pending ? `${pending.label}: sending in ${UNDO_SECONDS} seconds. Undo or Send now. Escape undoes.` : ""}</p>
      {pending && <Running pending={pending} />}
    </>
  );
}

/** Focus would fall to the page when the countdown goes: put it back on the panel. */
const toPanel = (selector?: string) =>
  requestAnimationFrame(() => {
    const button = selector ? document.querySelector<HTMLElement>(selector) : null;
    const target = button?.offsetParent ? button : document.querySelector<HTMLElement>('.dk-side [role="tab"][aria-selected="true"]');
    target?.focus({ preventScroll: true });
  });

function Running({ pending }: { pending: Pending }) {
  const { setPending } = useDesk();
  const [left, setLeft] = useState(UNDO_SECONDS);
  /** Where the reviewer was going when they were stopped. */
  const [away, setAway] = useState<{ go: () => void } | null>(null);
  const undoButton = useRef<HTMLButtonElement>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const settled = useRef(false);
  const mounted = useRef(true);

  const send = () => {
    if (settled.current) return;
    settled.current = true;
    setPending(null);
    pending.send();
    toPanel();
  };
  const undo = () => {
    settled.current = true;
    setPending(null);
    toPanel(`[data-verdict="${pending.id}"]`);
  };

  useEffect(() => {
    if (away) return;
    if (left <= 0) return send();
    const timer = setTimeout(() => setLeft(left - 1), 1000);
    return () => clearTimeout(timer);
  }, [left, away]);
  useEffect(() => {
    if (away) dialog.current?.showModal();
    else dialog.current?.close();
  }, [away]);

  useEffect(() => {
    mounted.current = true;
    undoButton.current?.focus({ preventScroll: true });
    const hold = (event: Event, go: () => void) => {
      if (settled.current) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      setAway({ go });
    };
    const onClick = (event: MouseEvent) => {
      const link = (event.target as Element).closest?.("a[href]") as HTMLAnchorElement | null;
      if (link && leaves(event, link)) hold(event, () => link.click());
    };
    const onSubmit = (event: SubmitEvent) => {
      const form = event.target as HTMLFormElement;
      // Only a form that goes somewhere, such as signing out.
      if (form.hasAttribute("data-leaves")) hold(event, () => form.requestSubmit());
    };
    // The browser's back and forward, where it lets a page hold them.
    const history = (window as { navigation?: EventTarget & { traverseTo(key: string): unknown } }).navigation;
    const onTraverse = (event: Event) => {
      const move = event as Event & { navigationType?: string; destination: { key: string } };
      if (move.navigationType === "traverse" && move.cancelable) hold(move, () => history!.traverseTo(move.destination.key));
    };
    const onUnload = (event: BeforeUnloadEvent) => {
      if (!settled.current) event.preventDefault();
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !document.querySelector("dialog[open]")) undo();
    };
    window.addEventListener("click", onClick, true);
    window.addEventListener("submit", onSubmit, true);
    window.addEventListener("beforeunload", onUnload);
    history?.addEventListener("navigate", onTraverse);
    document.addEventListener("keydown", onKey);
    return () => {
      mounted.current = false;
      window.removeEventListener("click", onClick, true);
      window.removeEventListener("submit", onSubmit, true);
      window.removeEventListener("beforeunload", onUnload);
      history?.removeEventListener("navigate", onTraverse);
      document.removeEventListener("keydown", onKey);
      // Gone some other way: say so rather than drop it quietly.
      setTimeout(() => !mounted.current && !settled.current && window.alert(NOT_SENT));
    };
  }, []);

  return (
    <div className="dk-count" role="group" aria-label="Decision being sent">
      <span><strong>{pending.label}</strong>: sending in {left}s. Nothing is sent until then.</span>
      <span className="flex gap-2">
        <button ref={undoButton} type="button" className="hc-btn hc-btn-outline hc-btn-sm" onClick={undo}>Undo</button>
        <Button small onClick={send}>Send now</Button>
      </span>
      <dialog ref={dialog} className="hc-dialog" aria-labelledby="dk-leave" onCancel={undo} onClose={() => setAway(null)}>
        <div className="rv-ask">
          <h2 id="dk-leave" className="hc-heading">Your decision is being sent. Send now or undo?</h2>
          <p>Send now keeps you here, so you see that it went. Undo keeps your draft and takes you on.</p>
          <div className="rv-actions rv-ask-buttons">
            <Button variant="outline" onClick={() => { const go = away?.go; undo(); go?.(); }}>Undo</Button>
            <Button onClick={send}>Send now</Button>
          </div>
        </div>
      </dialog>
    </div>
  );
}

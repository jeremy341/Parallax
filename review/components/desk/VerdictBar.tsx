"use client";

// Pinned at the bottom of the decision panel: what is still missing, the verdicts, and five seconds to take one back.
// Adapted from loadout's ReviewVerdictBar; see NOTICE.md.
import { useEffect, useRef, useState, type ReactNode } from "react";
import type { Need } from "@/lib/desk/rules";
import { Button } from "../ui";

export const UNDO_SECONDS = 5;

export interface Verdict {
  id: string;
  label: string;
  variant?: "primary" | "outline" | "danger";
  missing: () => Need[];
  /** Shown between the first and second press, such as the reasons. */
  step?: ReactNode;
  send: () => void;
}

export function VerdictBar({ verdicts, summary, blocked, extra }: { verdicts: Verdict[]; summary?: ReactNode; blocked?: boolean; extra?: ReactNode }) {
  const [armed, setArmed] = useState<string | null>(null);
  const [waiting, setWaiting] = useState<{ id: string; left: number; send: () => void } | null>(null);
  const undo = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!waiting) return;
    if (waiting.left <= 0) {
      setWaiting(null);
      waiting.send();
      return;
    }
    const timer = setTimeout(() => setWaiting({ ...waiting, left: waiting.left - 1 }), 1000);
    return () => clearTimeout(timer);
  }, [waiting]);
  const counting = waiting !== null;
  useEffect(() => {
    if (counting) undo.current?.focus({ preventScroll: true });
  }, [counting]);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      setWaiting(null);
      setArmed(null);
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);

  const shown = verdicts.find((v) => v.id === armed) ?? verdicts[0];
  const needs = shown?.missing() ?? [];
  const focus = (name: string) => {
    const field = document.querySelector<HTMLElement>(`[data-need="${name}"]`);
    field?.scrollIntoView({ block: "center" });
    (field?.matches("input, textarea, select") ? field : field?.querySelector<HTMLElement>("input, textarea, select, button"))?.focus({ preventScroll: true });
  };
  const press = (verdict: Verdict) => {
    // A verdict with a step shows it first; the second press sends.
    if (verdict.step && armed !== verdict.id) return setArmed(verdict.id);
    const left = verdict.missing();
    setArmed(verdict.id);
    if (left.length) return focus(left[0].name);
    setWaiting({ id: verdict.id, left: UNDO_SECONDS, send: verdict.send });
  };

  return (
    <div className="dk-bar" role="group" aria-label="Verdict" data-counting={waiting ? true : undefined}>
      {/* Said once, not on every tick. */}
      <p role="status" className="sr-only">{waiting ? `Sending in ${UNDO_SECONDS} seconds. Undo or Send now. Escape undoes.` : ""}</p>
      {waiting ? (
        <div className="dk-countdown">
          <span aria-hidden><strong>{verdicts.find((v) => v.id === waiting.id)?.label}</strong>: sending in {waiting.left}s. Nothing is sent until then.</span>
          <span className="flex gap-2">
            <button ref={undo} type="button" className="hc-btn hc-btn-outline hc-btn-sm" onClick={() => setWaiting(null)}>Undo</button>
            <Button small onClick={() => { setWaiting(null); waiting.send(); }}>Send now</Button>
          </span>
        </div>
      ) : (
        <>
          {armed && shown.step}
          {summary && <p className="hc-muted text-sm">{summary}</p>}
          {needs.length > 0 && !blocked && (
            <p className="dk-needs">
              <span>{shown.label} still needs</span>
              <button type="button" onClick={() => focus(needs[0].name)}>{needs[0].label}</button>
              {needs.length > 1 && <span>and {needs.length - 1} more</span>}
            </p>
          )}
          <div className="dk-bar-row">
            {verdicts.map((verdict, i) => (
              <Button key={verdict.id} variant={verdict.variant} small={verdict.variant === "danger"} disabled={blocked}
                className={verdict.variant === "danger" ? "dk-apart" : ""} aria-pressed={verdict.step ? armed === verdict.id : undefined}
                data-verdict={verdict.variant === "danger" ? undefined : i === 0 ? "first" : i === 1 ? "second" : undefined} onClick={() => press(verdict)}>
                {verdict.label}
              </Button>
            ))}
          </div>
          {extra}
        </>
      )}
    </div>
  );
}

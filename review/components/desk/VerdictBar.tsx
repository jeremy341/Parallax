"use client";

// Pinned at the bottom of the decision panel: what is still missing, and the verdicts. The wait before one is sent is
// Countdown.tsx. Adapted from loadout's ReviewVerdictBar; see NOTICE.md.
import { useEffect, useState, type ReactNode } from "react";
import type { Need } from "@/lib/desk/rules";
import { Button } from "../ui";
import { useDesk } from "./DeskState";

export interface Verdict {
  /** Keys bind to this: see lib/desk/keys.ts. */
  id: "approved" | "changes" | "rejected" | "ban" | "confirm" | "back" | "ban_overturn" | "ban_confirm";
  label: string;
  variant?: "primary" | "outline" | "danger";
  missing: () => Need[];
  /** Shown between the first and second press, such as the reasons. */
  step?: ReactNode;
  send: () => void;
}

export function VerdictBar({ verdicts, summary, blocked }: { verdicts: Verdict[]; summary?: ReactNode; blocked?: boolean }) {
  const { pending, setPending } = useDesk();
  const [armed, setArmed] = useState<string | null>(null);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setArmed(null);
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);
  if (pending) return null;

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
    setPending({ id: verdict.id, label: verdict.label, send: verdict.send });
  };

  return (
    <div className="dk-bar" role="group" aria-label="Verdict">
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
        {verdicts.map((verdict) => (
          <Button key={verdict.id} variant={verdict.variant} small={verdict.variant === "danger"} disabled={blocked}
            className={verdict.variant === "danger" ? "dk-apart" : ""} aria-pressed={verdict.step ? armed === verdict.id : undefined}
            data-verdict={verdict.id} onClick={() => press(verdict)}>
            {verdict.label}
          </Button>
        ))}
      </div>
    </div>
  );
}

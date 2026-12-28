"use client";

// [ ] previous and next, r repository, d demo, Ctrl+Enter approve or confirm, Ctrl+Shift+Enter request changes. They click the real
// buttons, so checks and the undo wait work as with a mouse. Adapted from loadout's ReviewShortcuts; see NOTICE.md.
import { useEffect } from "react";
import { verdictSelector } from "@/lib/desk/keys";
import { typing } from "../shell/CommandPalette";

const KEYS: Record<string, string> = { "[": '[data-shortcut="prev"]', "]": '[data-shortcut="next"]', r: '[data-link="repo"]', d: '[data-link="demo"]' };

export function DeskKeys() {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.isComposing || document.querySelector("dialog[open]")) return;
      let selector: string | undefined;
      if (event.key === "Enter" && (event.ctrlKey || event.metaKey) && !event.altKey) {
        // Typing in a box outside the decision panel is not a verdict.
        if (typing(event.target) && !(event.target as HTMLElement).closest("[data-review-form]")) return;
        // Also when nothing is pressed: the browser would otherwise press whichever button has focus.
        event.preventDefault();
        selector = verdictSelector(event.shiftKey);
      } else if (!event.ctrlKey && !event.metaKey && !event.altKey && !typing(event.target)) selector = KEYS[event.key];
      const target = selector ? document.querySelector<HTMLElement>(selector) : null;
      if (!target) return;
      event.preventDefault();
      // The verdict is made on the Review tab: show it first.
      if (target.dataset.verdict) document.querySelector<HTMLElement>('[data-tab="review"]')?.click();
      target.click();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);
  return null;
}

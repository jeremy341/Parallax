// Up and Down move between the sidebar's links and headings, Home and End jump, Left closes a group and Right opens it.
// Adapted from loadout's railKeys; see NOTICE.md.
import type { KeyboardEvent } from "react";

export function stepIndex(key: string, at: number, count: number): number {
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  if (key === "ArrowDown") return Math.min(at + 1, count - 1);
  if (key === "ArrowUp") return Math.max(at - 1, 0);
  return at;
}

export function onRailKeyDown(event: KeyboardEvent<HTMLElement>) {
  const target = event.target as HTMLElement;
  if (target.matches(".rv-rail-head") && (event.key === "ArrowLeft" || event.key === "ArrowRight")) {
    if ((event.key === "ArrowLeft") !== (target.getAttribute("aria-expanded") === "true")) return;
    event.preventDefault();
    target.click();
    return;
  }
  if (!["Home", "End", "ArrowDown", "ArrowUp"].includes(event.key)) return;
  const stops = [...event.currentTarget.querySelectorAll<HTMLElement>(".rv-rail-link, .rv-rail-head")].filter((el) => el.offsetParent !== null);
  const at = stops.indexOf(target);
  if (at < 0) return;
  event.preventDefault();
  stops[stepIndex(event.key, at, stops.length)].focus();
}

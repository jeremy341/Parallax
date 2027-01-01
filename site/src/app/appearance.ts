// The appearance choice kept in this browser. public/theme.js puts it on the page.
import { useSyncExternalStore } from "react";

export const APPEARANCES = [["system", "System"], ["light", "Light"], ["dark", "Dark"]] as const;
export type Appearance = (typeof APPEARANCES)[number][0];

const KEY = "parallax.theme";
const EVENT = "parallax:appearance";

/** False where light-dark() is missing: the page is then always light and no switch is offered. */
export const canChooseAppearance = () => typeof CSS === "undefined" || CSS.supports("color", "light-dark(red, red)");

export const appearanceFrom = (stored: string | null): Appearance => (stored === "light" || stored === "dark" ? stored : "system");

function read(): Appearance {
  try {
    return appearanceFrom(localStorage.getItem(KEY));
  } catch {
    return "system";
  }
}

export function setAppearance(next: Appearance): void {
  try {
    if (next === "system") localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, next);
  } catch {
    // Storage is off: the choice can't be kept, so the page stays as the system has it.
  }
  window.dispatchEvent(new Event(EVENT));
}

const subscribe = (changed: () => void) => {
  window.addEventListener(EVENT, changed);
  window.addEventListener("storage", changed);
  return () => {
    window.removeEventListener(EVENT, changed);
    window.removeEventListener("storage", changed);
  };
};

export const useAppearance = () => useSyncExternalStore(subscribe, read, () => "system" as const);

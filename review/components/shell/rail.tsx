"use client";

// Where the sidebar stands: wide, icons only, or a drawer (small screens, and while one submission is open).
// Adapted from loadout's RailState; see NOTICE.md.
import { usePathname } from "next/navigation";
import { createContext, useContext, useEffect, useLayoutEffect, useState, useSyncExternalStore, type ReactNode } from "react";
import { isDeskPath } from "@/lib/nav";
import { readStored, writeStored } from "@/lib/stored";
import { Glyph } from "../ui";

const PREF = "parallax-review-rail";
const NARROW = "(max-width: 1023.98px)";

interface Rail {
  collapsed: boolean;
  docked: boolean;
  open: boolean;
  toggle: () => void;
  close: () => void;
}

const Context = createContext<Rail | null>(null);
export const useRail = () => useContext(Context)!;

function subscribe(changed: () => void) {
  const query = window.matchMedia(NARROW);
  query.addEventListener("change", changed);
  return () => query.removeEventListener("change", changed);
}

export function RailProvider({ children }: { children: ReactNode }) {
  const pathname = usePathname();
  const desk = isDeskPath(pathname);
  const narrow = useSyncExternalStore(subscribe, () => window.matchMedia(NARROW).matches, () => false);
  const [icons, setIcons] = useState(false);
  const [open, setOpen] = useState(false);
  // Widths are not animated until the remembered choice is in.
  const [ready, setReady] = useState(false);

  useLayoutEffect(() => {
    setIcons(readStored(PREF) === "icons");
    setReady(true);
  }, []);
  useEffect(() => setOpen(false), [pathname]);

  const docked = !desk && !narrow;
  const toggle = () => {
    if (!docked) return setOpen((now) => !now);
    writeStored(PREF, icons ? "wide" : "icons");
    setIcons(!icons);
  };

  return (
    <Context.Provider value={{ collapsed: desk || icons, docked, open, toggle, close: () => setOpen(false) }}>
      <div className="rv-frame" data-desk={desk || undefined} data-ready={ready || undefined}>{children}</div>
    </Context.Provider>
  );
}

export function RailToggle() {
  const rail = useRail();
  const label = !rail.docked ? "Open menu" : rail.collapsed ? "Expand menu" : "Collapse menu";
  return (
    <button type="button" className="hc-btn hc-btn-ghost hc-btn-icon rv-rail-toggle" aria-label={label} title={label}
      aria-expanded={rail.docked ? !rail.collapsed : rail.open} onClick={rail.toggle}>
      <Glyph name="menu" />
    </button>
  );
}

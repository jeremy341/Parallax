"use client";

// What both columns share: the submission, the draft (stretches are left out on the left and sent from the right),
// and what was opened from this page.
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { draftKey, emptyDraft, isEmpty, parseDraft, type Draft } from "@/lib/desk/draft";
import { reviewMode, type Mode } from "@/lib/desk/rules";
import { readStored, writeStored } from "@/lib/stored";
import type { Desk, Opened, Workspace } from "@/lib/types";

/** A verdict waiting out its five seconds. */
export interface Pending { id: string; label: string; send: () => void }

interface State {
  w: Workspace;
  desk: Desk;
  mode: Mode;
  /** The guidelines changed and this reviewer has not read them: nothing can be claimed or decided. */
  unread: boolean;
  draft: Draft;
  set: (change: Partial<Draft> | ((draft: Draft) => Partial<Draft>)) => void;
  clear: () => void;
  markOpened: (what: "repo" | "demo") => void;
  opened: () => Opened;
  /** While one waits, the form is locked. */
  pending: Pending | null;
  setPending: (next: Pending | null) => void;
}

const Context = createContext<State | null>(null);
export const useDesk = () => useContext(Context)!;

/** A part of the panel that must not change while a verdict is being sent. */
export function Locked({ children }: { children: ReactNode }) {
  return <div className="dk-lock" inert={useDesk().pending !== null}>{children}</div>;
}

export function DeskState({ w, desk, children }: { w: Workspace; desk: Desk; children: ReactNode }) {
  const key = draftKey(desk.you.username, w.program.slug, w.id, w.round);
  const [draft, setDraft] = useState<Draft>(emptyDraft);
  const [loaded, setLoaded] = useState(false);
  const [pending, setPending] = useState<Pending | null>(null);
  const seen = useRef<Opened>({ repo: false, demo: false, secs: 0 });

  useEffect(() => {
    setDraft(parseDraft(readStored(key)));
    setLoaded(true);
  }, [key]);
  useEffect(() => {
    if (!loaded) return;
    try {
      if (isEmpty(draft)) localStorage.removeItem(key);
      else writeStored(key, JSON.stringify(draft));
    } catch {}
  }, [draft, key, loaded]);
  // Only time the page is actually showing.
  useEffect(() => {
    const timer = setInterval(() => document.visibilityState === "visible" && seen.current.secs++, 1000);
    return () => clearInterval(timer);
  }, []);

  const set = useCallback<State["set"]>((change) => setDraft((now) => ({ ...now, ...(typeof change === "function" ? change(now) : change) })), []);
  const clear = useCallback(() => setDraft(emptyDraft()), []);
  const markOpened = useCallback((what: "repo" | "demo") => void (seen.current[what] = true), []);
  const opened = useCallback(() => ({ ...seen.current }), []);
  const mode = reviewMode(w);
  const unread = desk.you.can.review && desk.guidelines.read < desk.guidelines.version;

  const value = useMemo(() => ({ w, desk, mode, unread, draft, set, clear, markOpened, opened, pending, setPending }), [w, desk, mode, unread, draft, set, clear, markOpened, opened, pending]);
  return <Context.Provider value={value}>{children}</Context.Provider>;
}

"use client";

// Ctrl K or "/": jump to a page or a submission. "?" lists the keys. Adapted from loadout's palette; see NOTICE.md.
import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useRef, useState } from "react";
import { isDeskPath, navFor, programHref, submissionHref } from "@/lib/nav";
import type { You } from "@/lib/types";
import { Glyph } from "../ui";

interface Hit { id: number; title: string; username: string }

const KEYS: [string, string][] = [
  ["Ctrl K or /", "Search"],
  ["?", "This list"],
  ["[", "Narrow or widen the sidebar"],
  ["n", "Review next, on a queue"],
  ["↑ ↓ Home End", "Move in the sidebar"],
  ["← →", "Close or open a sidebar group"],
  ["Esc", "Close"],
];

// While one submission is open.
const DESK_KEYS: [string, string][] = [
  ["Ctrl K or /", "Search"],
  ["?", "This list"],
  ["[ ]", "Previous and next submission"],
  ["r", "Open the repository"],
  ["d", "Open the demo"],
  ["Ctrl Enter", "Approve, or confirm on a second look"],
  ["Ctrl Shift Enter", "Request changes"],
  ["Esc", "Undo a verdict that is waiting, or close"],
];

export const typing = (target: EventTarget | null) => target instanceof HTMLElement && target.closest("input, textarea, select, [contenteditable]") !== null;

export function CommandPalette({ slug, you, onToggleRail }: { slug: string; you: You; onToggleRail: () => void }) {
  const desk = isDeskPath(usePathname());
  const search = useRef<HTMLDialogElement>(null);
  const keys = useRef<HTMLDialogElement>(null);
  const [q, setQ] = useState("");
  const [found, setFound] = useState<Hit[]>([]);
  const [cursor, setCursor] = useState(0);

  const show = () => {
    if (search.current?.open) return;
    setQ("");
    setCursor(0);
    search.current?.showModal();
  };

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        show();
        return;
      }
      if (event.ctrlKey || event.metaKey || event.altKey || typing(event.target) || document.querySelector("dialog[open]")) return;
      if (event.key === "/") {
        event.preventDefault();
        show();
      } else if (event.key === "?") keys.current?.showModal();
      else if (event.key === "[" && !desk) onToggleRail();
    }
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [onToggleRail, desk]);

  useEffect(() => {
    setFound([]);
    if (q.trim().length < 2) return;
    const stop = new AbortController();
    const timer = setTimeout(async () => {
      const response = await fetch(`/review${programHref(slug, "search")}?q=${encodeURIComponent(q.trim())}`, { signal: stop.signal }).catch(() => null);
      if (response?.ok) setFound((await response.json()) as Hit[]);
    }, 200);
    return () => {
      clearTimeout(timer);
      stop.abort();
    };
  }, [q, slug]);

  const pages = navFor(you).filter((item) => item.label.toLowerCase().includes(q.trim().toLowerCase()));
  const hits = [
    ...pages.map((item) => ({ key: item.id, href: programHref(slug, item.path), label: item.label, note: "" })),
    ...found.map((s) => ({ key: `s${s.id}`, href: submissionHref(slug, s.id), label: s.title, note: s.username })),
  ];
  const at = Math.min(cursor, Math.max(hits.length - 1, 0));

  return (
    <>
      <button type="button" className="rv-search-trigger" onClick={show} aria-label="Search">
        <Glyph name="search" size={18} />
        <span>Search pages and the queue</span>
        <kbd aria-hidden>Ctrl K</kbd>
      </button>
      <dialog ref={search} className="hc-dialog" aria-label="Search" onClick={(e) => e.target === search.current && search.current.close()}>
        <input
          className="rv-palette-input" value={q} placeholder="Search pages and the queue" aria-label="Search pages and the queue" autoFocus
          role="combobox" aria-expanded aria-controls="rv-results" aria-autocomplete="list" aria-activedescendant={hits[at] ? `rv-hit-${hits[at].key}` : undefined}
          onChange={(e) => { setQ(e.target.value); setCursor(0); }}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              setCursor((at + (e.key === "ArrowDown" ? 1 : -1) + hits.length) % Math.max(hits.length, 1));
            } else if (e.key === "Enter" && hits[at]) {
              // A real click, so whatever holds a click on a link holds this too.
              e.preventDefault();
              search.current?.querySelector<HTMLAnchorElement>("a[data-on]")?.click();
            }
          }}
        />
        <div className="rv-results" id="rv-results" role="listbox" aria-label="Results">
          {hits.map((hit, i) => (
            <Link key={hit.key} id={`rv-hit-${hit.key}`} role="option" aria-selected={i === at} href={hit.href} prefetch={false} data-on={i === at || undefined} onClick={() => search.current?.close()}>
              <span>{hit.label}</span>
              <span className="hc-muted">{hit.note}</span>
            </Link>
          ))}
        </div>
        <p role="status" className="rv-none">{!hits.length ? "Nothing found." : ""}</p>
      </dialog>
      <dialog ref={keys} className="hc-dialog" aria-label="Keyboard shortcuts" onClick={(e) => e.target === keys.current && keys.current.close()}>
        <dl className="rv-keys">
          {(desk ? DESK_KEYS : KEYS).map(([key, what]) => (
            <div key={key} className="contents"><dt><kbd className="hc-kbd">{key}</kbd></dt><dd>{what}</dd></div>
          ))}
        </dl>
      </dialog>
    </>
  );
}

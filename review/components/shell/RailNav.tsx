"use client";

// The sidebar's links, in groups that open and close. Adapted from loadout's RailNav, RailGroup and RailLink; see NOTICE.md.
import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useState } from "react";
import { activeItem, GROUPS, navFor, programHref, type NavGroupId, type NavItem } from "@/lib/nav";
import { readStored, writeStored } from "@/lib/stored";
import type { Counts, You } from "@/lib/types";
import { Count, Glyph } from "../ui";
import { onRailKeyDown } from "./rail-keys";

const STORE = "parallax-review-groups";
type Open = Partial<Record<NavGroupId, boolean>>;

function remembered(): Open {
  try {
    return JSON.parse(readStored(STORE) ?? "{}") as Open;
  } catch {
    return {};
  }
}

export interface RailData { slug: string; you: You; counts: Counts }

export function RailNav({ slug, you, counts, collapsed }: RailData & { collapsed: boolean }) {
  const items = navFor(you);
  const active = activeItem(usePathname(), slug, items);
  // "Review" starts open; the group holding the page opens on arrival.
  const [open, setOpen] = useState<Open>({ review: true });
  useEffect(() => setOpen((now) => ({ ...now, ...remembered() })), []);
  useEffect(() => {
    if (active) setOpen((now) => ({ ...now, [active.group]: true }));
  }, [active?.group]);

  const toggle = (id: NavGroupId) => {
    const next = { ...open, [id]: !open[id] };
    writeStored(STORE, JSON.stringify(next));
    setOpen(next);
  };
  const number = (item: NavItem) => (item.count ? (counts[item.count] ?? 0) : 0);

  return (
    <nav aria-label="Review desk" className="rv-rail-nav" onKeyDown={onRailKeyDown}>
      {GROUPS.map((group) => {
        const inside = items.filter((item) => item.group === group.id);
        if (!inside.length) return null;
        const expanded = open[group.id] === true;
        const total = inside.reduce((sum, item) => sum + number(item), 0);
        return (
          <div key={group.id} className="rv-rail-group" data-open={expanded}>
            <button type="button" className="rv-rail-head" aria-expanded={expanded} onClick={() => toggle(group.id)}>
              <Glyph name={group.glyph} size={16} />
              <span className="rv-rail-label">{group.label}</span>
              {!expanded && active?.group === group.id && <><span className="rv-rail-dot" aria-hidden /><span className="sr-only">has the current page</span></>}
              {!expanded && total > 0 && <Count n={total} />}
              <Glyph name="down-caret" size={16} className="rv-rail-caret" />
            </button>
            <ul className="rv-rail-list">
              {inside.map((item) => (
                <li key={item.id}>
                  <Link href={programHref(slug, item.path)} prefetch={false} className="rv-rail-link" data-active={item === active || undefined}
                    aria-current={item === active ? "page" : undefined} title={collapsed ? item.label : undefined}>
                    <Glyph name={item.glyph} />
                    <span className="rv-rail-label">{item.label}</span>
                    {number(item) > 0 && <><Count n={number(item)} /><span className="sr-only">waiting</span></>}
                  </Link>
                </li>
              ))}
            </ul>
          </div>
        );
      })}
    </nav>
  );
}

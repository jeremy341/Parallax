"use client";

// The tab row over the queues, with the less used pages under "More". Adapted from loadout's ReviewTabs; see NOTICE.md.
import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useRef, useState } from "react";
import { activeItem, navFor, programHref, type NavItem } from "@/lib/nav";
import type { Counts, You } from "@/lib/types";
import { Count, Glyph } from "../ui";

export function ReviewTabs({ slug, you, counts }: { slug: string; you: You; counts: Counts }) {
  const pathname = usePathname();
  const items = navFor(you).filter((item) => item.tab);
  const active = activeItem(pathname, slug, items);
  return (
    <nav className="rv-tabs" aria-label="Review sections">
      {items.filter((item) => item.tab === "tab").map((item) => {
        const n = item.count ? (counts[item.count] ?? 0) : 0;
        return (
          <Link key={item.id} href={programHref(slug, item.path)} prefetch={false} className="rv-tab" aria-current={item === active ? "page" : undefined}>
            {item.label}
            {n > 0 && <Count n={n} />}
          </Link>
        );
      })}
      <More key={pathname} slug={slug} items={items.filter((item) => item.tab === "more")} active={active} />
    </nav>
  );
}

// Keyed by the path, so arriving on a page closes it.
function More({ slug, items, active }: { slug: string; items: NavItem[]; active?: NavItem }) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const current = items.find((item) => item === active);

  useEffect(() => {
    if (!open) return;
    const close = (event: Event) => {
      if (event instanceof KeyboardEvent ? event.key === "Escape" : !box.current?.contains(event.target as Node)) setOpen(false);
    };
    const events = ["pointerdown", "focusin", "keydown"];
    events.forEach((name) => document.addEventListener(name, close));
    return () => events.forEach((name) => document.removeEventListener(name, close));
  }, [open]);

  if (!items.length) return null;
  return (
    <div ref={box} className="rv-more">
      <button type="button" className="rv-tab" aria-expanded={open} aria-current={current ? "true" : undefined} onClick={() => setOpen(!open)}>
        {current?.label ?? "More"}
        <Glyph name="down-caret" size={16} />
      </button>
      {open && (
        <ul className="rv-more-menu">
          {items.map((item) => (
            <li key={item.id}>
              <Link href={programHref(slug, item.path)} prefetch={false} aria-current={item === active ? "page" : undefined}>{item.label}</Link>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

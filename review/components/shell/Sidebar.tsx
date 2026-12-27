"use client";

// The docked sidebar, and the same contents in a drawer. Adapted from loadout's Sidebar and RailDrawer; see NOTICE.md.
import Link from "next/link";
import { useEffect, useRef, type ReactNode } from "react";
import { programHref } from "@/lib/nav";
import { Glyph } from "../ui";
import { useRail } from "./rail";
import { RailNav, type RailData } from "./RailNav";

export interface SidebarProps extends RailData {
  name: string;
  programs: { slug: string; name: string }[];
  /** The account block, drawn on the server. */
  account: ReactNode;
}

function Switcher({ slug, name, programs, collapsed }: Pick<SidebarProps, "slug" | "name" | "programs"> & { collapsed: boolean }) {
  const box = useRef<HTMLDetailsElement>(null);
  useEffect(() => {
    const close = (event: Event) => {
      const escaped = event instanceof KeyboardEvent && event.key === "Escape";
      const outside = event.type === "pointerdown" && !box.current?.contains(event.target as Node);
      if (escaped || outside) box.current?.removeAttribute("open");
    };
    document.addEventListener("pointerdown", close);
    document.addEventListener("keydown", close);
    return () => {
      document.removeEventListener("pointerdown", close);
      document.removeEventListener("keydown", close);
    };
  }, []);
  return (
    <details ref={box} className="rv-switch" key={slug}>
      <summary title={collapsed ? name : "Switch program"}>
        <span className="rv-initial" aria-hidden>{name.slice(0, 1).toUpperCase()}</span>
        <span className="rv-rail-label rv-switch-name">{name}</span>
        <Glyph name="down-caret" size={16} className="rv-switch-caret" />
      </summary>
      <div className="rv-switch-menu">
        {programs.map((p) => (
          <Link key={p.slug} href={programHref(p.slug)} aria-current={p.slug === slug ? "true" : undefined}>{p.name}</Link>
        ))}
        <Link href="/">All programs</Link>
      </div>
    </details>
  );
}

function Contents({ collapsed, account, ...data }: SidebarProps & { collapsed: boolean }) {
  return (
    <>
      <Switcher {...data} collapsed={collapsed} />
      <RailNav {...data} collapsed={collapsed} />
      <div className="rv-rail-foot">{account}</div>
    </>
  );
}

export function Sidebar(props: SidebarProps) {
  const rail = useRail();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const el = dialog.current;
    if (!el || el.open === rail.open) return;
    if (rail.open) el.showModal();
    else el.close();
  }, [rail.open]);
  return (
    <>
      <aside id="rv-rail" className="rv-rail" data-collapsed={rail.collapsed}>
        <Contents {...props} collapsed={rail.collapsed} />
      </aside>
      {/* A modal dialog: Escape closes it and focus goes back to the menu button. */}
      <dialog ref={dialog} className="hc-dialog rv-drawer" aria-label="Menu" onClose={rail.close}
        onClick={(event) => {
          const target = event.target as HTMLElement;
          if (target === dialog.current || target.closest("a")) rail.close();
        }}>
        {rail.open && (
          <div className="rv-drawer-body">
            <div className="rv-drawer-head">
              <span>Parallax Review</span>
              <button type="button" className="hc-btn hc-btn-ghost hc-btn-icon" aria-label="Close menu" onClick={rail.close}>
                <Glyph name="view-close" />
              </button>
            </div>
            <Contents {...props} collapsed={false} />
          </div>
        )}
      </dialog>
    </>
  );
}

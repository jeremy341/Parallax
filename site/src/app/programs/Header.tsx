import { useEffect, useRef } from "react";
import Logo from "../../components/Logo";
import { routeHref, type View } from "./logic";
import { AppLink, go } from "./parts";
import type { Home, Program } from "./types";

export function Header({ home, program, location, view, invite }: { home: Home; program?: Program; location: string; view: View; invite: boolean }) {
  const lead = program?.role === "lead";
  const current = view === "submission" ? "queue" : view;
  const tabs: [View, string][] = [["queue", "Queue"], ["team", "Team"], ...(lead ? [["settings", "Checks & replies"], ["developers", "Developers"]] as [View, string][] : [])];
  return (
    <header className="pr-header">
      <div className="pr-bar">
        <AppLink className="pr-brand" location={location} to={{ program: program?.slug }}>
          <Logo className="h-4 w-[26px] shrink-0" />
          <span>Parallax Review</span>
        </AppLink>
        {home.programs.length > 0 && !invite && (
          <select className="rf-input pr-switch" name="program" aria-label="Program" value={program?.slug ?? ""} onChange={(e) => go(routeHref(location, { program: e.target.value }))}>
            {!program && <option value="" disabled>Choose a program</option>}
            {home.programs.map((p) => <option key={p.slug} value={p.slug}>{p.name}{p.waiting > 0 ? ` (${p.waiting} waiting)` : ""}</option>)}
          </select>
        )}
        <Account home={home} location={location} />
      </div>
      {program && (
        <nav className="pr-tabs" aria-label="Review">
          {tabs.map(([id, label]) => <AppLink key={id} className="ui-segment" location={location} to={{ program: program.slug, view: id }} current={current === id}>{label}</AppLink>)}
        </nav>
      )}
    </header>
  );
}

function Account({ home, location }: { home: Home; location: string }) {
  const menu = useRef<HTMLDetailsElement>(null);
  const { username, name } = home.user;
  useEffect(() => {
    const close = (event: Event) => {
      const el = menu.current;
      if (!el?.open) return;
      if (event instanceof KeyboardEvent) {
        if (event.key !== "Escape") return;
        el.querySelector("summary")?.focus();
      } else if (el.contains(event.target as Node)) return;
      el.open = false;
    };
    const events = ["keydown", "pointerdown", "parallax:navigate"];
    for (const e of events) window.addEventListener(e, close);
    return () => { for (const e of events) window.removeEventListener(e, close); };
  }, []);
  return (
    <details className="pr-account" ref={menu}>
      <summary aria-label={`Account: ${name ?? username}`}>
        <span className="app-account-avatar" aria-hidden="true">{(name ?? username).slice(0, 1).toUpperCase()}</span>
      </summary>
      <div className="ui-pop pr-menu">
        <p className="ui-caption">Signed in as @{username}</p>
        {home.can_create && <AppLink className="ui-option" location={location} to={{ view: "new" }}>Make a program</AppLink>}
        <a className="ui-option" href="/docs/reviewing/">How to review</a>
        <a className="ui-option" href="/docs/programs/">Developer docs</a>
        <a className="ui-option" href="/app/">Parallax dashboard</a>
        <form method="post" action="/auth/logout">
          <input type="hidden" name="csrf" value={home.csrf} />
          <button type="submit" className="ui-option">Sign out</button>
        </form>
      </div>
    </details>
  );
}

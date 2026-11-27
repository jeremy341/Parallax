// The frame around every /app/ page: sidebar, sample-data banner, and the loading, signed-out and error states.
import type { ReactNode } from "react";
import Logo from "../components/Logo";
import { dashboardHref, here, isDemo, navHref, NAV, refreshData, useMe, type Load } from "./api";
import { buttonClass } from "./ui/Button";
import { Icon } from "./ui/icons";
import { PageSkeleton } from "./ui/Skeleton";
import "./app-ui.css";

/** On a phone the sidebar is a scrolling row: bring the current entry into it without moving the page. */
const showInRow = (link: HTMLAnchorElement | null) => {
  const row = link?.parentElement;
  if (link && row) row.scrollLeft = link.offsetLeft - row.offsetLeft - (row.clientWidth - link.offsetWidth) / 2;
};

export function Shell({ children }: { children: ReactNode }) {
  const me = useMe();
  const demo = isDemo();
  const user = me.state === "ready" ? me.data.user : null;
  return (
    <div className="app-ui min-h-screen bg-black text-ink">
      {demo && (
        <p className="border-b border-line bg-card-2 px-4 py-2 text-center font-semibold">
          Sample data. Nothing on this page was tracked.
        </p>
      )}
      <div className="flex min-h-[calc(100vh-41px)] max-[901px]:block">
        <aside className={`sticky top-0 ${demo ? "h-[calc(100dvh-41px)]" : "h-dvh"} w-[16rem] shrink-0 p-[10px] max-[901px]:static max-[901px]:h-auto max-[901px]:w-full`}>
          <div className="flex h-full flex-col gap-3 rounded-[22px] bg-coal p-[10px] shadow-(--shadow-raised) max-[901px]:gap-2">
            <a className="flex h-10 items-center gap-2.5 rounded-[10px] px-2.5 text-[15px] font-bold" href={dashboardHref()}>
              <Logo className="h-4 w-[26px] shrink-0" />
              Parallax
            </a>
            <nav aria-label="Dashboard" className="ui-scroll flex flex-col gap-0.5 max-[901px]:flex-row max-[901px]:overflow-x-auto max-[901px]:pb-1">
              {NAV.map(([id, label]) => {
                const current = id === here();
                return (
                  <a key={id} ref={current ? showInRow : undefined} href={navHref(id)} aria-current={current ? "page" : undefined} className="ui-nav-row">
                    <Icon name={id} />
                    {label}
                  </a>
                );
              })}
            </nav>
            <nav aria-label="Account and evidence" className="flex flex-wrap gap-1 border-t border-line pt-2 text-[13px] min-[902px]:flex-col">
              <a className="ui-nav-row" href="/app/evidence/">Evidence &amp; reviews</a>
              <a className="ui-nav-row" href="/app/privacy/">Privacy &amp; account</a>
              <a className="ui-nav-row" href="/app/setup/">Connect a computer</a>
            </nav>
            <div className="mt-auto grid gap-0.5 max-[901px]:hidden">
              <a className="ui-nav-row" href="/docs/">
                <Icon name="docs" />
                Docs
              </a>
              {user && <span className="ui-label truncate px-2.5 py-2">{user.display_name ?? user.username}</span>}
            </div>
          </div>
        </aside>
        <main id="what" className="min-w-0 flex-1 px-[clamp(12px,2.4vw,32px)] pt-[22px] pb-10 max-[901px]:pt-1">
          <div className="mx-auto w-full max-w-[1160px]">{children}</div>
        </main>
      </div>
    </div>
  );
}

/** Renders the page only once its data is there; otherwise says plainly what is wrong. */
export function Gate<T>({ load, children }: { load: Load<T>; children: (data: T) => ReactNode }) {
  if (load.state === "ready") return <>
    {load.stale && <p role="status" className="mb-3 rounded-xl border border-line p-3 text-sm text-dim">Showing your last loaded data. {load.stale} <button className="underline" onClick={refreshData}>Retry</button></p>}
    {children(load.data)}
  </>;
  if (load.state === "loading") return <PageSkeleton />;
  const next = typeof window === "undefined" ? "/app/" : window.location.pathname + window.location.search;
  const text = {
    "signed-out": ["Sign in to see your time", "Your dashboard is only shown to you."],
    missing: ["Nothing here", "The server has nothing at this address."],
    error: ["Can't load this page", load.state === "error" ? load.message : ""],
  }[load.state];
  return (
    <div className="ui-widget mx-auto mt-16 max-w-[480px] items-center !p-8 text-center">
      <div>
        <h1 className="ui-page-title">{text[0]}</h1>
        <p className="mt-2 text-dim">{text[1]}</p>
      </div>
      {load.state === "signed-out" && <a className={buttonClass("primary", "lg")} href={`/auth/login?next=${encodeURIComponent(next)}`}>Sign in</a>}
      {load.state === "error" && (
        <a
          className={buttonClass("quiet", "lg")}
          href={typeof window === "undefined" ? "?demo=1" : `?${new URLSearchParams([...new URLSearchParams(window.location.search), ["demo", "1"]])}`}
        >
          See the page with sample data
        </a>
      )}
    </div>
  );
}

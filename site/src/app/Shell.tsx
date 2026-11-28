// The frame around every /app/ page: sidebar, sample-data banner, and the loading, signed-out and error states.
import type { MouseEvent, ReactNode } from "react";
import Logo from "../components/Logo";
import { dashboardHref, isDemo, useLocation, useMe, type Load } from "./api";
import { sidebarHref, sidebarSection, SIDEBAR } from "./dashboard-navigation";
import { profileHref, settingsHref } from "./api";
import { buttonClass } from "./ui/Button";
import { Icon } from "./ui/icons";
import { PageSkeleton } from "./ui/Skeleton";
import "./app-ui.css";

/** On a phone the sidebar is a scrolling row: bring the current entry into it without moving the page. */
const showInRow = (link: HTMLAnchorElement | null) => {
  const row = link?.parentElement;
  if (link && row) row.scrollLeft = link.offsetLeft - row.offsetLeft - (row.clientWidth - link.offsetWidth) / 2;
};

export function navigateWithinApp(event: MouseEvent<HTMLAnchorElement>) {
  const link = event.currentTarget;
  if (
    event.defaultPrevented ||
    event.button !== 0 ||
    event.metaKey ||
    event.ctrlKey ||
    event.shiftKey ||
    event.altKey ||
    (link.target && link.target !== "_self") ||
    link.hasAttribute("download")
  ) return;
  const destination = new URL(link.href, window.location.href);
  if (destination.origin !== window.location.origin || !destination.pathname.startsWith("/app/")) return;
  event.preventDefault();
  if (destination.href === window.location.href) return;
  window.history.pushState(null, "", destination);
  window.scrollTo(0, 0);
  window.dispatchEvent(new Event("parallax:navigate"));
}

export function Shell({ children, staffPage, profilePage, settingsPage, account }: { children: ReactNode; staffPage?: "admin" | "review"; profilePage?: boolean; settingsPage?: boolean; account?: ReturnType<typeof useMe> }) {
  const location = useLocation();
  const me = useMe(account === undefined);
  const currentAccount = account ?? me;
  const demo = isDemo(location);
  const user = currentAccount.state === "ready" ? currentAccount.data.user : null;
  // Sidebar links reflect the signed-in role; the destination still checks authorization.
  const admin = !demo && user?.role === "admin";
  const staff = admin || (!demo && user?.role === "reviewer");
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
            <a className="flex h-10 items-center gap-2.5 rounded-[10px] px-2.5 text-[15px] font-bold" href={dashboardHref(location)} onClick={navigateWithinApp}>
              <Logo className="h-4 w-[26px] shrink-0" />
              Parallax
            </a>
            <nav aria-label="Dashboard" className="ui-scroll flex flex-col gap-0.5 max-[901px]:flex-row max-[901px]:overflow-x-auto max-[901px]:pb-1">
              {SIDEBAR.map(([id, label, icon]) => {
                const current = !staffPage && !settingsPage && id === sidebarSection(location);
                return (
                  <a key={id} ref={current ? showInRow : undefined} href={sidebarHref(id, location)} onClick={navigateWithinApp} aria-current={current ? "page" : undefined} className="ui-nav-row">
                    <Icon name={icon} />
                    {label}
                  </a>
                );
              })}
              <a className="ui-nav-row" ref={settingsPage ? showInRow : undefined} aria-current={settingsPage ? "page" : undefined} href={settingsHref(location)} onClick={navigateWithinApp}>
                <Icon name="settings" />
                Settings
              </a>
              {staff && (
                <a className="ui-nav-row" ref={staffPage === "review" ? showInRow : undefined} aria-current={staffPage === "review" ? "page" : undefined} href="/app/review/" onClick={navigateWithinApp}>
                  <Icon name="review" />
                  Review
                </a>
              )}
              {admin && (
                <a className="ui-nav-row" ref={staffPage === "admin" ? showInRow : undefined} aria-current={staffPage === "admin" ? "page" : undefined} href="/app/admin/" onClick={navigateWithinApp}>
                  <Icon name="admin" />
                  Admin
                </a>
              )}
            </nav>
            <div className={`mt-auto grid gap-0.5${user ? "" : " max-[901px]:hidden"}`}>
              <a className="ui-nav-row max-[901px]:hidden" href="/docs/">
                <Icon name="docs" />
                Docs
              </a>
              {user && (
                <a className="ui-nav-row justify-between" href={profileHref(location)} onClick={navigateWithinApp} aria-current={profilePage ? "page" : undefined}>
                  <span className="truncate">{user.display_name ?? user.username}</span>
                  <Icon name="right" className="text-dim" />
                </a>
              )}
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
  if (load.state === "ready") return <>{children(load.data)}</>;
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

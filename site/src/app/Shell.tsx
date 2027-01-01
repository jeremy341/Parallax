// The frame around every /app/ page: sidebar, sample-data banner, and the loading, signed-out and error states.
import { useRef, type MouseEvent, type ReactNode } from "react";
import Logo from "../components/Logo";
import HatchDefs from "../components/HatchDefs";
import { dashboardHref, isDemo, useLocation, useMe, type Load } from "./api";
import { sidebarHref, sidebarSection, SIDEBAR } from "./dashboard-navigation";
import { profileHref, settingsHref } from "./api";
import { buttonClass } from "./ui/Button";
import { Icon } from "./ui/icons";
import { PageSkeleton } from "./ui/Skeleton";
import { SegmentedControl } from "./ui/SegmentedControl";
import { Keys, showShortcuts } from "./Keys";
import { APPEARANCES, setAppearance, useAppearance } from "./appearance";
import { ConnectedMoment } from "./signup/ConnectedMoment";
import { SignedOut } from "./signup/SignedOut";
import "./app-ui.css";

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
  push(destination);
}

function push(destination: URL) {
  if (destination.href === window.location.href) return;
  window.history.pushState(null, "", destination);
  window.scrollTo(0, 0);
  window.dispatchEvent(new Event("parallax:navigate"));
}

/** The same for an address that no link was clicked for. */
export function goTo(href: string) {
  const destination = new URL(href, window.location.href);
  if (destination.origin === window.location.origin && destination.pathname.startsWith("/app/")) push(destination);
  else window.location.assign(destination);
}

export function Shell({ children, staffPage, profilePage, settingsPage, programsPage, account }: { children: ReactNode; staffPage?: "admin" | "review"; profilePage?: boolean; settingsPage?: boolean; programsPage?: boolean; account?: ReturnType<typeof useMe> }) {
  const location = useLocation();
  const me = useMe(account === undefined);
  const currentAccount = account ?? me;
  const demo = isDemo(location);
  const user = currentAccount.state === "ready" ? currentAccount.data.user : null;
  // Sidebar links reflect the signed-in role; the destination still checks authorization.
  const admin = !demo && user?.role === "admin";
  const staff = admin || (!demo && user?.role === "reviewer");
  const leads = currentAccount.state === "ready" && currentAccount.data.programs === true;
  const drawer = useRef<HTMLDialogElement>(null);
  const appearance = useAppearance();
  const follow = (event: MouseEvent<HTMLAnchorElement>) => {
    navigateWithinApp(event);
    if (!event.defaultPrevented || event.button === 0) drawer.current?.close();
  };
  const sidebar = (
    <div className="app-sidebar-inner">
      <a className="app-brand" href={dashboardHref(location)} onClick={follow}>
        <Logo className="h-6 w-6 shrink-0" />
        <span>Parallax</span>
      </a>
      <nav aria-label="Dashboard" className="app-sidebar-nav ui-scroll">
        <div className="app-nav-group">
          <p className="app-nav-heading">Workspace</p>
          {SIDEBAR.map(([id, label, icon]) => {
            const current = !staffPage && !settingsPage && !profilePage && !programsPage && id === sidebarSection(location);
            return <a key={id} href={sidebarHref(id, location)} onClick={follow} aria-current={current ? "page" : undefined} className="ui-nav-row">
              <Icon name={icon} />{label}
            </a>;
          })}
        </div>
        <div className="app-nav-group">
          <p className="app-nav-heading">Account</p>
          <a className="ui-nav-row" aria-current={settingsPage ? "page" : undefined} href={settingsHref(location)} onClick={follow}>
            <Icon name="settings" />Settings
          </a>
          {leads && <a className="ui-nav-row" aria-current={programsPage ? "page" : undefined} href="/app/programs/" onClick={follow}><Icon name="review" />Programs</a>}
          <a className="ui-nav-row" href="/docs/"><Icon name="docs" />Docs</a>
          <button type="button" className="ui-nav-row app-keys-row" onClick={() => { drawer.current?.close(); showShortcuts(); }}><Icon name="keys" />Shortcuts<kbd aria-hidden="true">?</kbd></button>
        </div>
        {staff && <div className="app-nav-group">
          <p className="app-nav-heading">Staff</p>
          <a className="ui-nav-row" aria-current={staffPage === "review" ? "page" : undefined} href="/app/review/" onClick={follow}><Icon name="review" />Review</a>
          {admin && <a className="ui-nav-row" aria-current={staffPage === "admin" ? "page" : undefined} href="/app/admin/" onClick={follow}><Icon name="admin" />Admin</a>}
        </div>}
      </nav>
      <div className="app-appearance"><SegmentedControl label="Appearance" value={appearance} options={APPEARANCES} onChange={setAppearance} /></div>
      {user && <a className="app-account" href={profileHref(location)} onClick={follow} aria-current={profilePage ? "page" : undefined}>
        <span className="app-account-avatar" aria-hidden="true">{(user.display_name || user.username).slice(0, 1).toUpperCase()}</span>
        <span className="app-account-name"><strong>{user.display_name ?? user.username}</strong><small>View profile</small></span>
        <Icon name="right" />
      </a>}
    </div>
  );
  return (
    <div className="app-ui app-shell min-h-screen bg-canvas text-ink">
      <HatchDefs />
      <Keys go={goTo} />
      {user && !demo && <ConnectedMoment />}
      <div className="app-shell-layout">
        <aside className="app-sidebar">{sidebar}</aside>
        <dialog ref={drawer} className="app-drawer" aria-label="Dashboard navigation">
          <button className="app-drawer-close" type="button" aria-label="Close navigation" onClick={() => drawer.current?.close()}>×</button>
          {sidebar}
        </dialog>
        <div className="app-main-column">
          {demo && <aside className="app-demo-banner" aria-label="About this data">Sample data. Nothing on this page was tracked.</aside>}
          <header className="app-shell-header">
            <div className="app-shell-header-inner">
              <button className="app-menu-button" type="button" aria-label="Open navigation" aria-haspopup="dialog" onClick={() => drawer.current?.showModal()}>
                <span aria-hidden="true">☰</span>
              </button>
              <a className="app-header-brand" href={dashboardHref(location)} onClick={follow}>
                <Logo className="h-5 w-5 shrink-0" />
                <span>Parallax</span>
              </a>
              <a className="app-header-action" href="/docs/">Documentation <span aria-hidden="true">↗</span></a>
            </div>
          </header>
          <main id="what" className="app-content"><div className="app-content-inner">{children}</div></main>
        </div>
      </div>
    </div>
  );
}

/** A page that failed to load, or has nothing at its address (no `message`). */
function PageProblem({ message }: { message?: string }) {
  const sample = typeof window === "undefined" ? "?demo=1" : `?${new URLSearchParams([...new URLSearchParams(window.location.search), ["demo", "1"]])}`;
  return (
    <section className="ui-widget problem" role={message === undefined ? undefined : "alert"}>
      <h1 className="ui-page-title">{message === undefined ? "Nothing here" : "Can't load this page"}</h1>
      <p className="problem-line">{message ?? "The server has nothing at this address."}</p>
      {message !== undefined && <div className="problem-actions">
        <button type="button" className={buttonClass("primary")} onClick={() => window.location.reload()}>Try again</button>
        <a className={buttonClass()} href={sample}>See the page with sample data</a>
      </div>}
    </section>
  );
}

/** Renders the page only once its data is there; otherwise says plainly what is wrong. */
export function Gate<T>({ load, children }: { load: Load<T>; children: (data: T) => ReactNode }) {
  if (load.state === "ready") return <>{children(load.data)}</>;
  if (load.state === "loading") return <PageSkeleton />;
  // Typed as a plain boolean so that it does not narrow `load` for the signed-out screen below.
  const broken: boolean = load.state === "missing" || load.state === "error";
  if (broken) return <PageProblem message={load.state === "error" ? load.message : undefined} />;
  const next = typeof window === "undefined" ? "/app/" : window.location.pathname + window.location.search;
  if (load.state === "signed-out") return <SignedOut next={next} />;
  const text = {
    missing: ["Nothing here", "The server has nothing at this address."],
    error: ["Can't load this page", load.state === "error" ? load.message : ""],
  }[load.state];
  return (
    <div className="ui-widget mx-auto mt-16 max-w-[480px] items-center !p-8 text-center">
      <div>
        <h1 className="ui-page-title">{text[0]}</h1>
        <p className="mt-2 text-dim">{text[1]}</p>
      </div>
      {load.state === "error" && <div className="flex flex-wrap justify-center gap-2">
        <button type="button" className={buttonClass("primary", "lg")} onClick={() => window.location.reload()}>Try again</button>
        <a
          className={buttonClass("quiet", "lg")}
          href={typeof window === "undefined" ? "?demo=1" : `?${new URLSearchParams([...new URLSearchParams(window.location.search), ["demo", "1"]])}`}
        >
          See the page with sample data
        </a>
      </div>}
    </div>
  );
}

// The page frame for public profiles. It has no dashboard sidebar or navigation: only the logo, the docs and dashboard links, and a banner saying the page is public.
import type { ReactNode } from "react";
import HatchDefs from "../components/HatchDefs";
import Logo from "../components/Logo";
import "./app-ui.css";
import "./publicShell.css";

export function PublicShell({ title, banner = "Public profile", children }: { title: string; banner?: string; children: ReactNode }) {
  return (
    <div className="app-ui public-shell">
      <HatchDefs />
      <title>{`${title} | Parallax`}</title>
      <header className="public-top">
        <div className="public-top-inner">
          <a className="public-brand" href="/">
            <Logo className="public-logo" />
            <span>Parallax</span>
          </a>
          <nav aria-label="Site" className="public-links">
            <a className="public-link" href="/docs/">Documentation</a>
            <a className="public-link" href="/app/">Dashboard</a>
          </nav>
        </div>
      </header>
      <aside className="public-banner" aria-label="Page type">{banner}</aside>
      <main id="what" className="public-main">
        <div className="public-column">
          <h1 className="public-title">{title}</h1>
          {children}
        </div>
      </main>
    </div>
  );
}

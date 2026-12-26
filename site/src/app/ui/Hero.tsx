// The two page headings of the app. PageHero is the flat orange field, kept for a page's one bold moment.
// PageHead is the same type on the canvas, for every other page.
import type { ReactNode } from "react";
import { DitherEdge, DitherField, HeroMark } from "./dither";
import "./hero.css";

export function PageHero({ children, mark = false, className = "" }: { children: ReactNode; mark?: boolean; className?: string }) {
  return (
    <header className={`app-hero${mark ? " app-hero-marked" : ""} ${className}`}>
      {/* The mark first, so the field finds it when it starts. */}
      {mark && <HeroMark />}
      <DitherField />
      <div className="app-hero-body">{children}</div>
      <DitherEdge className="app-hero-edge" rows={6} fill="var(--canvas)" />
    </header>
  );
}

export function PageHead({ title, children, actions }: { title: string; children?: ReactNode; actions?: ReactNode }) {
  return (
    <header className="page-head">
      <div className="min-w-0">
        <h1 className="ui-page-title page-head-title">{title}</h1>
        {children && <p className="page-head-line">{children}</p>}
      </div>
      {actions}
    </header>
  );
}

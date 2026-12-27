// The desk's parts, styled by styles/base.css. Adapted from loadout's ui.tsx; see NOTICE.md.
import Icon from "@hackclub/icons";
import Link from "next/link";
import type { ComponentProps, ReactNode } from "react";
import { count } from "@/lib/format";
import { pageWindow } from "@/lib/paging";
import { isWebLink } from "@/lib/safeUrl";

export type Tone = "neutral" | "success" | "danger" | "warning" | "accent";
type Glyph = ComponentProps<typeof Icon>["glyph"];

export function Glyph({ name, size = 20, className }: { name: string; size?: number; className?: string }) {
  return <Icon glyph={name as Glyph} size={size} className={className} aria-hidden />;
}

type Variant = "primary" | "outline" | "ghost" | "danger";
export function buttonClass(variant: Variant = "primary", small = false) {
  return ["hc-btn", variant !== "primary" && `hc-btn-${variant}`, small && "hc-btn-sm"].filter(Boolean).join(" ");
}

export function Button({ variant, small, className = "", ...props }: ComponentProps<"button"> & { variant?: Variant; small?: boolean }) {
  return <button type="button" className={`${buttonClass(variant, small)} ${className}`} {...props} />;
}

export function Badge({ tone = "neutral", children }: { tone?: Tone; children: ReactNode }) {
  return <span className="hc-badge" data-tone={tone}>{children}</span>;
}

export function Count({ n }: { n: number }) {
  return <span className="hc-count">{count(n)}</span>;
}

export function Card({ children, flush = false, className = "" }: { children: ReactNode; flush?: boolean; className?: string }) {
  return <section className={`hc-card ${className}`} data-density={flush ? "flush" : undefined}>{children}</section>;
}

export function PageHeader({ title, description, actions }: { title: ReactNode; description?: ReactNode; actions?: ReactNode }) {
  return (
    <header className="hc-page-head">
      <div>
        <h1 className="hc-title">{title}</h1>
        {description && <p className="hc-page-desc">{description}</p>}
      </div>
      {actions && <div className="hc-page-actions">{actions}</div>}
    </header>
  );
}

export function Table({ headers, children }: { headers: ReactNode[]; children: ReactNode }) {
  return (
    <div className="hc-table-wrap">
      <table className="hc-table">
        <thead><tr>{headers.map((header, i) => <th key={i} scope="col">{header}</th>)}</tr></thead>
        <tbody>{children}</tbody>
      </table>
    </div>
  );
}

export function Callout({ tone = "neutral", children }: { tone?: Tone; children: ReactNode }) {
  return <div className="hc-callout" data-tone={tone} role={tone === "danger" ? "alert" : undefined}>{children}</div>;
}

export function EmptyState({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div className="hc-empty">
      <p>{title}</p>
      {children && <p>{children}</p>}
    </div>
  );
}

export function Pagination({ page, pages, hrefFor }: { page: number; pages: number; hrefFor: (page: number) => string }) {
  if (pages <= 1) return null;
  const step = (to: number, label: string, text: string) =>
    to >= 1 && to <= pages ? <Link className="hc-page-link" href={hrefFor(to)} aria-label={label}>{text}</Link> : null;
  return (
    <nav className="hc-pages" aria-label="Pages">
      {step(page - 1, "Previous page", "‹")}
      {pageWindow(page, pages).map((item, i) =>
        item === "gap" ? <span key={`gap${i}`} className="hc-muted">…</span> : (
          <Link key={item} className="hc-page-link" href={hrefFor(item)} aria-current={item === page ? "page" : undefined}>{item}</Link>
        ),
      )}
      {step(page + 1, "Next page", "›")}
    </nav>
  );
}

/** A link a person typed: a new tab, and only when it is a plain web address. */
export function ExternalLink({ href, children }: { href: string; children: ReactNode }) {
  if (!isWebLink(href)) return <span>{children}</span>;
  return <a className="hc-link" href={href} target="_blank" rel="noopener noreferrer">{children}</a>;
}

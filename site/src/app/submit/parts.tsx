import type { ReactNode } from "react";
import { isDemo } from "../api";
import { Gate, navigateWithinApp } from "../Shell";
import { buttonClass } from "../ui/Button";
import type { Load } from "../api";
import { statusWord, webLink } from "./logic";

/** An address inside the app that keeps the sample flag. */
export function appHref(base: string, location: string, params: Record<string, string | number> = {}) {
  const query = new URLSearchParams();
  if (isDemo(location)) query.set("demo", new URL(location, "http://parallax.local").searchParams.get("demo") || "1");
  for (const [key, value] of Object.entries(params)) query.set(key, String(value));
  const text = query.toString();
  return text ? `${base}?${text}` : base;
}

/** Which list of the review queue the address names, to carry on to the next page. */
export function listed(location: string): Record<string, string> {
  const query = new URL(location, "http://parallax.local").searchParams;
  return Object.fromEntries(["show", "program"].flatMap((key) => (query.get(key) ? [[key, query.get(key)!]] : [])));
}

export function go(href: string) {
  window.history.pushState(null, "", href);
  window.scrollTo(0, 0);
  window.dispatchEvent(new Event("parallax:navigate"));
}

export function AppLink({ href, className = "ui-link", onClick, children }: { href: string; className?: string; onClick?: () => void; children: ReactNode }) {
  return <a className={className} href={href} onClick={(event) => { onClick?.(); navigateWithinApp(event); }}>{children}</a>;
}

export function StatusChip({ status, label }: { status: string; label?: string }) {
  return <span className="rf-chip" data-status={status}>{label ?? statusWord(status)}</span>;
}

/** A link a participant typed: shown in full, and only made a link when it is an ordinary web address. */
export function Outside({ url, children }: { url: string | null; children?: ReactNode }) {
  const href = webLink(url);
  if (!href) return <span className="rf-break">{url || "Not given"}</span>;
  return <a className="ui-link rf-break" href={href} target="_blank" rel="noopener noreferrer nofollow">{children ?? url}<span aria-hidden="true"> ↗</span></a>;
}

/** Errors stay on screen next to what caused them. */
export function Problem({ children }: { children: ReactNode }) {
  return children ? <p className="rf-problem" role="alert">{children}</p> : null;
}

export function Loaded<T>({ load, back, retry, children }: { load: Load<T>; back: string; retry: () => void; children: (data: T) => ReactNode }) {
  if (load.state === "missing" || load.state === "error") {
    return (
      <section className="ui-widget" role="alert">
        <h2 className="ui-widget-title">{load.state === "missing" ? "Nothing here" : "Couldn't load this"}</h2>
        <p className="text-dim">{load.state === "missing" ? "It may have been removed, or this account cannot open it." : load.message}</p>
        <p className="rf-actions">
          {load.state === "error" && <button type="button" className={buttonClass("primary")} onClick={retry}>Try again</button>}
          <AppLink className={buttonClass()} href={back}>Back</AppLink>
        </p>
      </section>
    );
  }
  return <Gate load={load}>{children}</Gate>;
}

export function Empty({ title, text, children }: { title: string; text: string; children?: ReactNode }) {
  return (
    <section className="ui-widget">
      <div className="ui-empty">
        <h2 className="ui-label">{title}</h2>
        <p className="ui-caption mx-auto mt-1 max-w-[46ch]">{text}</p>
        {children && <p className="rf-actions mt-3 justify-center">{children}</p>}
      </div>
    </section>
  );
}

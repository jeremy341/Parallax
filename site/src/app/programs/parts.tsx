import { useState, type MouseEvent, type ReactNode } from "react";
import type { Load } from "../api";
import { Button, buttonClass, type ButtonVariant } from "../ui/Button";
import { PageSkeleton } from "../ui/Skeleton";
import { routeHref, statusWord, webLink, type Route } from "./logic";

export function go(href: string) {
  window.history.pushState(null, "", href);
  window.scrollTo(0, 0);
  window.dispatchEvent(new Event("parallax:navigate"));
}

export function AppLink({ to, location, className = "ui-link", current, children }: { to: Partial<Route>; location: string; className?: string; current?: boolean; children: ReactNode }) {
  const href = routeHref(location, to);
  const follow = (event: MouseEvent) => {
    if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    go(href);
  };
  return <a className={className} href={href} onClick={follow} aria-current={current ? "page" : undefined}>{children}</a>;
}

export function StatusChip({ status, label }: { status: string; label?: string }) {
  return <span className="rf-chip" data-status={status}>{label ?? statusWord(status)}</span>;
}

/** A link somebody typed: shown in full, and only made a link when it is an ordinary web address. */
export function Outside({ url, children }: { url: string | null; children?: ReactNode }) {
  const href = webLink(url);
  if (!href) return <span className="rf-break">{url || "Not given"}</span>;
  return <a className="ui-link rf-break" href={href} target="_blank" rel="noopener noreferrer nofollow">{children ?? url}<span aria-hidden="true"> ↗</span></a>;
}

/** Errors stay on screen next to what caused them. */
export function Problem({ children }: { children: ReactNode }) {
  return children ? <p className="rf-problem" role="alert">{children}</p> : null;
}

export function Loaded<T>({ load, retry, children }: { load: Load<T>; retry: () => void; children: (data: T) => ReactNode }) {
  if (load.state === "ready") return <>{children(load.data)}</>;
  if (load.state === "loading") return <PageSkeleton />;
  const signedOut = load.state === "signed-out";
  return (
    <section className="ui-widget" role="alert">
      <h1 className="ui-widget-title">{signedOut ? "You are signed out" : load.state === "missing" ? "Nothing here" : "Couldn't load this"}</h1>
      <p className="text-dim">{signedOut ? "Reload the page to sign in again." : load.state === "error" ? load.message : "It may have been removed, or this account cannot open it."}</p>
      <p className="rf-actions">
        <button type="button" className={buttonClass("primary")} onClick={signedOut ? () => window.location.reload() : retry}>{signedOut ? "Reload" : "Try again"}</button>
      </p>
    </section>
  );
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

/** A short explanation behind a small button. */
export function Info({ about, children }: { about: string; children: ReactNode }) {
  return (
    <details className="rf-info">
      <summary aria-label={`About ${about}`}><span aria-hidden="true">i</span></summary>
      <p>{children}</p>
    </details>
  );
}

export function CopyButton({ value, label = "Copy" }: { value: string; label?: string }) {
  const [state, setState] = useState("");
  return (
    <Button size="sm" onClick={() => navigator.clipboard.writeText(value).then(() => setState("Copied"), () => setState("Select and copy it"))}>
      <span aria-live="polite">{state || label}</span>
    </Button>
  );
}

/** A secret or link the server shows only once. */
export function Once({ title, value, onDone }: { title: string; value: string; onDone: () => void }) {
  return (
    <div className="rf-confirm" role="status">
      <p><strong>{title}</strong> <span className="text-dim">Shown only now.</span></p>
      <code className="rf-code">{value}</code>
      <p className="rf-actions"><CopyButton value={value} /><Button size="sm" variant="ghost" onClick={onDone}>Done</Button></p>
    </div>
  );
}

/** A button that asks before it does something that cannot be taken back. */
export function Sure({ label, ask, yes, name, variant = "ghost", disabled, onYes }: { label: string; ask: string; yes: string; name?: string; variant?: ButtonVariant; disabled?: boolean; onYes: () => void }) {
  const [asking, setAsking] = useState(false);
  if (!asking) return <Button size="sm" variant={variant} disabled={disabled} aria-label={name} onClick={() => setAsking(true)}>{label}</Button>;
  return (
    <span className="rf-sure" role="group" aria-label={ask}>
      <span>{ask}</span>
      <Button size="sm" disabled={disabled} autoFocus onClick={() => { setAsking(false); onYes(); }}>{yes}</Button>
      <Button size="sm" variant="ghost" onClick={() => setAsking(false)}>Cancel</Button>
    </span>
  );
}

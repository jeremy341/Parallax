// A titled card on a dashboard page. It never clips, so chart tooltips can reach past its edges.
import type { ReactNode } from "react";

export function Widget({ title, meta, hint, actions, children, className = "" }: { title: string; meta?: ReactNode; hint?: ReactNode; actions?: ReactNode; children: ReactNode; className?: string }) {
  return (
    <section className={`ui-widget ${className}`}>
      <div className="ui-widget-head">
        <div className="min-w-0">
          <h2 className="ui-widget-title">{title}</h2>
          {meta && <p className="ui-caption mt-0.5">{meta}</p>}
        </div>
        {hint && <p className="ui-widget-hint">{hint}</p>}
        {actions}
      </div>
      <div className="min-w-0">{children}</div>
    </section>
  );
}

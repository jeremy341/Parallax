// A day as one column per hour: how many of its 60 minutes were counted. Markup only, so the home page can render it
// without React in the browser; the dashboard passes its handlers in.
import type { ButtonHTMLAttributes, Ref } from "react";
import "./hour-columns.css";

export interface HourColumn {
  /** Counted seconds in the hour. */
  seconds: number;
  /** What is written under the column. */
  tick: string;
  /** What the column says when it is pointed at, focused or tapped. */
  label: string;
}

type Handlers = ButtonHTMLAttributes<HTMLButtonElement> & { ref?: Ref<HTMLButtonElement>; "data-on"?: boolean };

export function HourColumns({ columns, picked, column }: { columns: HourColumn[]; picked?: boolean; column?: (index: number) => Handlers }) {
  return (
    <div className="hc" role="group" aria-label="Counted time, hour by hour. Arrow keys move between hours." data-many={columns.length > 12 || undefined} data-picked={picked || undefined}>
      {columns.map((c, i) => (
        <button key={i} type="button" className="hc-col" tabIndex={i ? -1 : 0} aria-label={c.label} data-read={c.label} {...column?.(i)}>
          <span className="hc-track">
            {c.seconds > 0 && <i style={{ height: `${Math.min(1, c.seconds / 3600) * 100}%` }} />}
          </span>
          <span className="hc-tick" aria-hidden="true">{c.tick}</span>
        </button>
      ))}
    </div>
  );
}

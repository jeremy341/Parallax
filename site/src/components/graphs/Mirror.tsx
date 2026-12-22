// The "seen twice" chart: the same stretch of time as two
// views on one scale. You grow up from the middle line, the agent grows down from it. They are never added.
import { useState, type KeyboardEvent } from "react";
import { duration } from "../../app/format";

export interface MirrorColumn {
  /** Short label under the column, may be empty to keep the axis quiet. */
  tick: string;
  /** Full name for the readout and the table. */
  name: string;
  /** Your seconds. */
  up: number;
  /** The part of `up` during which the agent ran too. */
  both: number;
  /** Agent runtime in seconds. */
  down: number;
}

interface Props {
  columns: MirrorColumn[];
  /** Seconds that fill one half. */
  max: number;
  /** Accessible name of the chart. */
  label: string;
  /** What one column is, for the readout. */
  unit: string;
  height?: number;
}

export default function Mirror({ columns, max, label, unit, height = 240 }: Props) {
  const [selected, setSelected] = useState<number | null>(null);
  const pct = (seconds: number) => (seconds <= 0 ? 0 : Math.max(2, Math.min(100, (seconds / max) * 100)));
  const half = height / 2;

  function onKeyDown(event: KeyboardEvent) {
    const last = columns.length - 1;
    const next =
      event.key === "ArrowRight" ? (selected === null ? 0 : Math.min(last, selected + 1))
      : event.key === "ArrowLeft" ? (selected === null ? last : Math.max(0, selected - 1))
      : event.key === "Home" ? 0
      : event.key === "End" ? last
      : null;
    if (event.key === "Escape") setSelected(null);
    if (next === null) return;
    event.preventDefault();
    setSelected(next);
  }

  const at = selected === null ? undefined : columns[selected];

  return (
    <figure className="m-0 min-w-0">
      <div className="flex gap-3 max-[481px]:gap-2">
        <div className="grid w-10 flex-none grid-rows-2 text-[12px] text-dim" style={{ height }} aria-hidden="true">
          <span className="self-end pb-1">You</span>
          <span className="self-start pt-1">Agent</span>
        </div>
        <div
          className="grid min-w-0 flex-1 auto-cols-[minmax(0,1fr)] grid-flow-col outline-offset-4 focus-visible:outline-2 focus-visible:outline-accent"
          role="application"
          aria-label={`${label} You are above the line, the agent below it. Use the arrow keys to read each ${unit}.`}
          tabIndex={0}
          onKeyDown={onKeyDown}
          onPointerLeave={() => setSelected(null)}
        >
          {columns.map((c, i) => (
            <div
              key={c.name}
              className={`flex min-w-0 flex-col px-0.5 max-[641px]:px-px ${selected === i ? "bg-card-2" : ""}`}
              onPointerEnter={() => setSelected(i)}
              onPointerDown={() => setSelected(i)}
            >
              <div className="flex flex-col justify-end border-b border-ink" style={{ height: half }}>
                {c.up > c.both && (
                  <i className="block w-full rounded-t-[4px] bg-you forced-colors:bg-[CanvasText]" style={{ height: `${pct(c.up - c.both)}%` }} />
                )}
                {c.both > 0 && (
                  <i
                    className={`block w-full bg-accent-deep forced-colors:bg-[CanvasText] ${c.up > c.both ? "" : "rounded-t-[4px]"}`}
                    style={{ height: `${pct(c.both)}%` }}
                  />
                )}
              </div>
              <div style={{ height: half }}>
                <i
                  className="block w-full rounded-b-[4px] forced-colors:border forced-colors:border-[CanvasText]"
                  style={{ height: `${pct(c.down)}%`, background: "var(--hatch-fill)" }}
                />
              </div>
              <span className="h-[18px] text-[12px] leading-[18px] whitespace-nowrap text-dim tabular-nums" aria-hidden="true">{c.tick}</span>
            </div>
          ))}
        </div>
      </div>

      <p className="mt-2 ml-[52px] min-h-[2.8em] text-[13px] leading-[1.4] text-dim max-[481px]:ml-12" aria-live="polite">
        {at
          ? `${at.name}: you active ${duration(at.up)}, agent running ${duration(at.down)}, both at once ${duration(at.both)}.`
          : `Each column is one ${unit}. A full half is ${duration(max)}.`}
      </p>

      <details className="ml-[52px] text-[13px] text-dim max-[481px]:ml-12">
        <summary className="w-fit cursor-pointer">Show as a table</summary>
        <table className="mt-2 border-collapse tabular-nums">
          <caption className="sr-only">{label}</caption>
          <thead>
            <tr className="text-ink">
              {["Time", "You active", "Agent running", "Both at once"].map((head) => (
                <th key={head} scope="col" className="border-b border-line py-1 pr-4 text-left font-medium">{head}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {columns.filter((c) => c.up > 0 || c.down > 0).map((c) => (
              <tr key={c.name}>
                <th scope="row" className="border-b border-line py-1 pr-4 text-left font-normal">{c.name}</th>
                {[c.up, c.down, c.both].map((seconds, i) => <td key={i} className="border-b border-line py-1 pr-4">{duration(seconds)}</td>)}
              </tr>
            ))}
          </tbody>
        </table>
      </details>
    </figure>
  );
}

// Today, hour by hour, seen twice: counted time grows up from the clock and agent runtime grows down.
// The two are never stacked or added. It only bins what the timeline below already shows.
import { useState, type KeyboardEvent, type PointerEvent } from "react";
import { activityClock, mergePeriods, secondsIn } from "../activity";
import { duration } from "../format";
import type { TodayDetail, TodaySpan } from "../types";

export function HourChart({ spans, detail }: { spans: TodaySpan[]; detail?: TodayDetail }) {
  const [choice, setChoice] = useState<number | null>(null);
  const { hours, label } = activityClock(detail);
  const counted = mergePeriods(spans, 0, hours);
  const runs = detail?.agent === undefined ? undefined : mergePeriods(detail.agent, 0, hours);
  const bins = Array.from({ length: Math.ceil(hours) }, (_, i) => ({
    start: i,
    end: Math.min(hours, i + 1),
    you: secondsIn(counted, i, i + 1),
    agent: runs && secondsIn(runs, i, i + 1),
  }));
  const latest = bins.reduce((last, bin, i) => (bin.you || bin.agent ? i : last), -1);
  if (latest < 0) return null;
  const at = Math.min(choice ?? latest, bins.length - 1);
  const bin = bins[at];
  const range = `${label(bin.start)} to ${label(bin.end)}`;
  const reading = `${duration(bin.you)} counted${bin.agent === undefined ? "" : `, agent ran ${duration(bin.agent)}`}`;

  function point(event: PointerEvent<HTMLDivElement>) {
    const box = event.currentTarget.getBoundingClientRect();
    if (!box.width) return;
    setChoice(Math.max(0, Math.min(bins.length - 1, Math.floor(((event.clientX - box.left) / box.width) * bins.length))));
  }

  function key(event: KeyboardEvent<HTMLDivElement>) {
    const step: Record<string, number> = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1, PageUp: 6, PageDown: -6 };
    const next = event.key === "Home" ? 0 : event.key === "End" ? bins.length - 1 : step[event.key] ? at + step[event.key] : null;
    if (next === null) return;
    event.preventDefault();
    setChoice(Math.max(0, Math.min(bins.length - 1, next)));
  }

  return (
    <figure className="hour-chart">
      <p className="hour-chart-reading">
        <span>{range}</span>
        <b><i className="hour-chart-you" aria-hidden="true" />{duration(bin.you)} counted</b>
        {bin.agent !== undefined && <b><i className="hour-chart-agent" aria-hidden="true" />agent ran {duration(bin.agent)}</b>}
      </p>
      <div
        className="hour-chart-columns"
        role="slider"
        tabIndex={0}
        aria-label="Today hour by hour"
        aria-valuemin={1}
        aria-valuemax={bins.length}
        aria-valuenow={at + 1}
        aria-valuetext={`${range}: ${reading}`}
        onKeyDown={key}
        onPointerMove={(event) => { if (event.pointerType === "mouse") point(event); }}
        onPointerUp={point}
      >
        {bins.map((item, i) => (
          <span key={i} className="hour-chart-column" data-on={i === at || undefined} aria-hidden="true">
            <span className="hour-chart-up">{item.you > 0 && <i style={{ height: `${Math.max(6, Math.min(100, item.you / 36))}%` }} />}</span>
            {runs && <span className="hour-chart-down">{!!item.agent && <i style={{ height: `${Math.max(6, Math.min(100, item.agent / 36))}%` }} />}</span>}
          </span>
        ))}
      </div>
      <div className="hour-chart-axis" aria-hidden="true">
        {[0, 6, 12, 18].map((hour) => <span key={hour} style={{ left: `${(hour / bins.length) * 100}%` }}>{label(hour)}</span>)}
      </div>
    </figure>
  );
}

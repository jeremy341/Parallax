import { useMemo, useState, type KeyboardEvent, type MouseEvent } from "react";
import { ACTIVITY_LANES, activityClock, activityWindows, secondsIn } from "./activity";
import { duration } from "./format";
import type { Period, TodayDetail, TodaySpan } from "./types";
import "./activity-timeline.css";

const STEP = 0.25; // Inspect a 15-minute interval while drawing bars at their real times.
const percent = (hour: number, total: number) => `${hour / total * 100}%`;
const extent = (period: Period, hours: number) => ({ left: percent(period.start_h, hours), width: percent(period.end_h - period.start_h, hours) });

export function ActivityTimeline({ spans, detail, agentTotal }: { spans: TodaySpan[]; detail?: TodayDetail; agentTotal: number }) {
  const { hours, label, timezone } = useMemo(() => activityClock(detail), [detail]);
  const { lanes, overlap } = useMemo(() => activityWindows(spans, hours, detail?.you, detail?.agent), [spans, hours, detail]);
  const plotLanes = ACTIVITY_LANES.filter((lane) => lane.id !== "input" || detail?.you !== undefined);
  const active = plotLanes.flatMap((lane) => lanes[lane.id] ?? []);
  const first = active.reduce((min, p) => Math.min(min, p.start_h), hours);
  const max = Math.ceil(hours / STEP) - 1;
  const [selection, setSelection] = useState<number | null>(null);
  const selected = Math.min(selection ?? (first < hours ? Math.floor(first / STEP) : 0), max);
  const from = selected * STEP;
  const to = Math.min(hours, from + STEP);
  const time = `${label(from, true)}–${label(to, true)}`;
  const overlapText = overlap === undefined ? "Not reported" : duration(secondsIn(overlap, from, to));

  const ticks = [0, ...Array.from({ length: Math.ceil(hours / 4) - 1 }, (_, i) => (i + 1) * 4).filter((hour) => hour <= hours - 3), hours];
  const move = (event: MouseEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    const fraction = (event.clientX - box.left) / box.width;
    setSelection(Math.max(0, Math.min(max, Math.floor(fraction * hours / STEP))));
  };
  const key = (event: KeyboardEvent<HTMLDivElement>) => {
    const offset: Record<string, number> = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1, PageUp: 4, PageDown: -4 };
    const next = event.key === "Home" ? 0 : event.key === "End" ? max : offset[event.key] ? selected + offset[event.key] : null;
    if (next === null) return;
    event.preventDefault();
    setSelection(Math.max(0, Math.min(next, max)));
  };
  const reading = plotLanes.map((lane) => {
    const periods = lanes[lane.id];
    return { ...lane, total: periods === undefined ? "Not reported" : duration(secondsIn(periods)), slice: periods === undefined ? "Not reported" : duration(secondsIn(periods, from, to)) };
  });

  return (
    <figure className="activity-timeline" aria-label="Activity lanes on the same clock">
      <div className="activity-timeline-grid">
        <div className="activity-timeline-labels">
          {reading.map((lane) => (
            <div className="activity-timeline-label" key={lane.id} title={lane.description}>
              <span className="activity-timeline-swatch" style={{ background: lane.colour }} aria-hidden="true" />
              <div>
                <b>{lane.label}</b>
                <span className="activity-timeline-total">{lane.total}</span>
              </div>
            </div>
          ))}
        </div>
        <div
          className="activity-timeline-plot"
          role="slider"
          tabIndex={0}
          aria-label="Inspect activity by time"
          aria-valuemin={0}
          aria-valuemax={max}
          aria-valuenow={selected}
          aria-valuetext={`${time}: ${reading.map((lane) => `${lane.label} ${lane.slice}`).join(", ")}. Counted during an agent run: ${overlapText}.`}
          onKeyDown={key}
          onMouseMove={move}
          onClick={move}
        >
          {ticks.slice(1, -1).map((hour) => <i className="activity-timeline-rule" key={hour} style={{ left: percent(hour, hours) }} aria-hidden="true" />)}
          {overlap?.map((period) => <i className="activity-timeline-overlap" key={period.start_h} style={extent(period, hours)} aria-hidden="true" />)}
          <i className="activity-timeline-selection" style={extent({ start_h: from, end_h: to }, hours)} aria-hidden="true" />
          {reading.map((lane) => (
            <div className="activity-timeline-row" key={lane.id} aria-hidden="true">
              {lanes[lane.id]?.map((period) => <i className="activity-timeline-interval" key={period.start_h} style={{ ...extent(period, hours), background: lane.colour }} />)}
            </div>
          ))}
        </div>
        <span className="activity-timeline-clock">{timezone ? "Account time" : "Local time"}</span>
        <div className="activity-timeline-axis" aria-hidden="true">
          {ticks.map((hour, i) => <span key={hour} data-edge={i === 0 ? "start" : i === ticks.length - 1 ? "end" : undefined} data-intermediate={i % 2 === 1 && i !== ticks.length - 1 ? true : undefined} style={{ left: percent(hour, hours) }}>{label(hour)}</span>)}
        </div>
      </div>
      <div className="activity-timeline-reading">
        <div className="activity-timeline-reading-head">
          <b>{time}</b>
          <span>
            <i aria-hidden="true" /> Counted during an agent run: <strong>{overlapText}</strong>
          </span>
        </div>
        <dl className="activity-timeline-readings">
          {reading.map((lane) => <div key={lane.id}><dt>{lane.label}</dt><dd>{lane.slice}</dd></div>)}
        </dl>
      </div>
      <figcaption className="ui-caption">
        {active.length === 0 && <>No timed activity reported for today. </>}
        Prompt activity, editing, testing and other counted activity contribute to Counted today. Input and agent runs are not added. Prompt activity is an estimate, not exact drafting time.
        {overlap === undefined && <> Agent runtime ({duration(agentTotal)} today) has no timestamps in this report, so overlap is unknown.</>}
        {timezone && <> Times use your account timezone ({timezone}).</>}
      </figcaption>
    </figure>
  );
}

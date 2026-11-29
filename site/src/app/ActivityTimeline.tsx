import { useMemo, useState, type KeyboardEvent, type MouseEvent } from "react";
import { activityClock, activityDomain, activityTicks, activityWindows, COUNTED_LANES, secondsIn, SIGNAL_LANES } from "./activity";
import { duration } from "./format";
import type { Period, TodayDetail, TodaySpan } from "./types";
import { Button } from "./ui/Button";
import { Icon } from "./ui/icons";
import "./activity-timeline.css";

function segmentDuration(period: Period) {
  const seconds = Math.round((period.end_h - period.start_h) * 3600);
  return seconds <= 0 ? "Under 1s" : [Math.floor(seconds / 3600) ? Math.floor(seconds / 3600) + "h" : "", Math.floor(seconds / 60) % 60 ? Math.floor(seconds / 60) % 60 + "m" : "", seconds % 60 ? seconds % 60 + "s" : ""].filter(Boolean).join(" ");
}

export function ActivityTimeline({ spans, detail, agentTotal, countedTotal }: { spans: TodaySpan[]; detail?: TodayDetail; agentTotal: number; countedTotal: number }) {
  const { hours, label, timezone } = useMemo(() => activityClock(detail), [detail]);
  const { lanes, overlap } = useMemo(() => activityWindows(spans, hours, detail?.you, detail?.agent,
    Math.abs(secondsIn(spans, 0, hours) - countedTotal) <= 1), [spans, hours, detail, countedTotal]);
  const plotLanes = useMemo(() => [
    ...COUNTED_LANES.filter((lane) => !("optional" in lane) || lanes[lane.id].length > 0).map((lane) => ({ ...lane, counted: true })),
    ...SIGNAL_LANES.filter((lane) => lane.id === "agent" || (lane.id === "input" ? detail?.you !== undefined : !!lanes.outside?.length)).map((lane) => ({ ...lane, counted: false })),
  ], [lanes, detail?.you]);
  const segments = useMemo(() => plotLanes.flatMap((lane, row) => (lanes[lane.id] ?? []).map((period) => ({ key: lane.id + ":" + period.start_h, lane, row, period })))
    .sort((a, b) => a.period.start_h - b.period.start_h || a.row - b.row), [lanes, plotLanes]);
  const [zoomStart, zoomEnd] = useMemo(() => activityDomain(segments.map(({ period }) => period), hours), [segments, hours]);
  const canZoom = zoomStart > 0 || zoomEnd < hours;
  const [fullDay, setFullDay] = useState(false);
  const showFull = fullDay || !canZoom;
  const start = showFull ? 0 : zoomStart;
  const end = showFull ? hours : zoomEnd;
  const width = end - start;
  const percent = (hour: number) => `${(hour - start) / width * 100}%`;
  const extent = (period: Period) => ({ left: percent(period.start_h), width: `${(period.end_h - period.start_h) / width * 100}%` });

  const [selectedKey, setSelectedKey] = useState<string | undefined>();
  const [hoverHour, setHoverHour] = useState<number>();
  const selectedIndex = Math.max(0, segments.findIndex((segment) => segment.key === selectedKey));
  const selected = segments[selectedIndex];
  const exactStart = selected ? label(selected.period.start_h, true) : "";
  const exactEnd = selected ? label(selected.period.end_h, true) : "";
  const exactDuration = selected ? segmentDuration(selected.period) : "";
  const status = selected?.lane.id === "input" ? "Evidence only" : selected?.lane.counted ? "Counted" : "Not counted";
  const cursor = hoverHour === undefined ? selected?.period.start_h : hoverHour < start || hoverHour > end ? selected?.period.start_h : hoverHour;

  const ticks = activityTicks(start, end);
  const midpoint = (start + end) / 2;
  const mobileTick = ticks.slice(1, -1).sort((a, b) => Math.abs(a - midpoint) - Math.abs(b - midpoint))[0];
  const move = (event: MouseEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    const hour = Math.max(start, Math.min(end, start + (event.clientX - box.left) / box.width * width));
    // A subpixel bar can still be selected by pointing at its visible 1px mark. Use the row to disambiguate overlaps.
    const tolerance = 0.75 / box.width * width;
    const row = Math.floor((event.clientY - box.top) / box.height * plotLanes.length);
    const match = segments.find((segment) => segment.row === row && segment.period.start_h <= hour && hour < segment.period.end_h)
      ?? segments.find((segment) => segment.row === row && segment.period.start_h - tolerance <= hour && hour <= segment.period.end_h + tolerance);
    if (match) setSelectedKey(match.key);
    setHoverHour(hour);
  };
  const selectIndex = (index: number) => {
    const next = segments[Math.max(0, Math.min(index, segments.length - 1))];
    if (next) setSelectedKey(next.key);
    setHoverHour(undefined);
  };
  const key = (event: KeyboardEvent<HTMLDivElement>) => {
    const offset: Record<string, number> = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1, PageUp: 5, PageDown: -5 };
    const next = event.key === "Home" ? 0 : event.key === "End" ? segments.length - 1 : offset[event.key] ? selectedIndex + offset[event.key] : null;
    if (next === null) return;
    event.preventDefault();
    selectIndex(next);
  };

  return (
    <figure className="activity-timeline" aria-label="Activity lanes on the same clock">
      <div className="activity-timeline-window">
        <span className="ui-caption">{showFull ? "Showing the full day" : "Showing hours with activity"}</span>
        <Button size="sm" aria-pressed={showFull} disabled={!canZoom} onClick={() => { setHoverHour(undefined); setFullDay(!fullDay); }}>Full day</Button>
      </div>
      <div className="activity-timeline-grid">
        <div className="activity-timeline-labels">
          {plotLanes.map((lane) => {
            const periods = lanes[lane.id];
            return (
              <div className="activity-timeline-label" key={lane.id} title={lane.description}>
                <span className="activity-timeline-swatch" style={{ background: lane.colour }} aria-hidden="true" />
                <div>
                  <b>{lane.label}</b>
                  <span className="activity-timeline-total">{periods === undefined ? "Not reported" : duration(secondsIn(periods))}</span>
                </div>
              </div>
            );
          })}
        </div>
        <div
          className="activity-timeline-plot"
          role={selected ? "slider" : undefined}
          tabIndex={selected ? 0 : undefined}
          aria-label={selected ? "Inspect recorded activity segments" : undefined}
          aria-valuemin={selected ? 1 : undefined}
          aria-valuemax={selected ? segments.length : undefined}
          aria-valuenow={selected ? selectedIndex + 1 : undefined}
          aria-valuetext={selected ? `${selected.lane.label}, ${exactStart} to ${exactEnd}, ${exactDuration}, ${status}` : undefined}
          onKeyDown={key}
          onMouseMove={move}
          onMouseLeave={() => setHoverHour(undefined)}
          onClick={move}
        >
          {ticks.slice(1, -1).map((hour) => <i className="activity-timeline-rule" key={hour} style={{ left: percent(hour) }} aria-hidden="true" />)}
          {overlap?.map((period) => <i className="activity-timeline-overlap" key={period.start_h} style={extent(period)} aria-hidden="true" />)}
          {cursor !== undefined && <i className="activity-timeline-selection" style={{ left: percent(cursor) }} aria-hidden="true" />}
          {plotLanes.map((lane) => (
            <div className="activity-timeline-row" key={lane.id} data-activity={lane.id} aria-hidden="true">
              {lanes[lane.id]?.map((period) => (
                <i className="activity-timeline-interval" key={period.start_h} data-selected={selected?.period === period || undefined} style={{ ...extent(period), background: lane.colour }} />
              ))}
            </div>
          ))}
        </div>
        <span className="activity-timeline-clock">{timezone ? "Account time" : "Local time"}</span>
        <div className="activity-timeline-axis" aria-hidden="true">
          {ticks.map((hour, i) => <span key={hour} data-edge={i === 0 ? "start" : i === ticks.length - 1 ? "end" : undefined} data-intermediate={i !== 0 && i !== ticks.length - 1 && hour !== mobileTick ? true : undefined} style={{ left: percent(hour) }}>{label(hour)}</span>)}
        </div>
      </div>
      {selected ? (
        <div className="activity-timeline-reading">
          <div className="activity-timeline-reading-head">
            <strong><i aria-hidden="true" style={{ background: selected.lane.colour }} />{selected.lane.label}</strong>
            <span className="activity-timeline-segment-time">{exactStart}–{exactEnd} · {exactDuration}</span>
          </div>
          <p className="ui-caption activity-timeline-reason"><b>{status + "."}</b> {selected.lane.description}</p>
          <div className="activity-timeline-controls" aria-label="Browse activity segments" role="group">
            <Button size="sm" variant="ghost" aria-label="Previous segment" disabled={selectedIndex === 0} onClick={() => selectIndex(selectedIndex - 1)}><Icon name="left" /></Button>
            <Button size="sm" variant="ghost" aria-label="Next segment" disabled={selectedIndex === segments.length - 1} onClick={() => selectIndex(selectedIndex + 1)}><Icon name="right" /></Button>
          </div>
        </div>
      ) : <p className="activity-timeline-reading ui-caption">No timed activity reported for today.</p>}
      <figcaption className="ui-caption">
        {overlap?.length ? <>Shaded bands show counted time overlapping an agent run. </> : null}
        The input row is evidence, not additional credit. Where full timed details exist, the outside row shows input that did not count. Agent runtime is separate. Select a segment to see whether it counted and why.
        {overlap === undefined && <> Agent runtime ({duration(agentTotal)} today) has no timestamps in this report, so overlap is unknown.</>}
        {timezone && <> Times use your account timezone ({timezone}).</>}
      </figcaption>
    </figure>
  );
}

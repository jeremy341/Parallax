import { useId, useMemo, useState, type KeyboardEvent, type PointerEvent } from "react";
import { activityClock, activityDomain, activityTicks, activityWindows, overlapPeriods, secondsIn, SIGNAL_LANES, TIMELINE_LANES, timelineRows } from "./activity";
import { duration } from "./format";
import type { Period, TodayDetail, TodaySpan } from "./types";
import { Button } from "./ui/Button";
import { Icon } from "./ui/icons";
import { SegmentedControl } from "./ui/SegmentedControl";
import "./activity-timeline.css";

function segmentDuration(period: Period) {
  const seconds = secondsIn([period]);
  return seconds <= 0 ? "Under 1s" : [
    Math.floor(seconds / 3600) ? Math.floor(seconds / 3600) + "h" : "",
    Math.floor(seconds / 60) % 60 ? Math.floor(seconds / 60) % 60 + "m" : "",
    seconds % 60 ? seconds % 60 + "s" : "",
  ].filter(Boolean).join(" ");
}

const rangeOptions = [["active", "Active hours"], ["day", "Full day"]] as const;

export function ActivityTimeline({ spans, detail, agentTotal, countedTotal }: { spans: TodaySpan[]; detail?: TodayDetail; agentTotal: number; countedTotal: number }) {
  const readingId = useId();
  const evidenceId = useId();
  const { hours, label, timezone } = useMemo(() => activityClock(detail), [detail]);
  const { lanes } = useMemo(() => activityWindows(spans, hours, detail?.you, detail?.agent,
    Math.abs(secondsIn(spans, 0, hours) - countedTotal) <= 1), [spans, hours, detail, countedTotal]);

  const [range, setRange] = useState<"active" | "day">("active");
  const [evidence, setEvidence] = useState(false);
  const [choice, setChoice] = useState<{ key: string; hour: number }>();
  const summary = useMemo(() => timelineRows(lanes), [lanes]);
  // Evidence-only input does not determine the default zoom.
  const [zoomStart, zoomEnd] = useMemo(() => activityDomain(summary.map(({ period }) => period), hours), [summary, hours]);
  const canZoom = zoomStart > 0 || zoomEnd < hours;
  const showFull = range === "day" || !canZoom;
  const start = showFull ? 0 : zoomStart;
  const end = showFull ? hours : zoomEnd;
  const width = end - start;
  const chartRows = [
    ...TIMELINE_LANES,
    ...(evidence ? [SIGNAL_LANES[0], SIGNAL_LANES[2]] : []),
  ];
  const allSegments = useMemo(() => evidence ? timelineRows(lanes, true) : summary, [evidence, lanes, summary]);
  const segments = useMemo(() => allSegments.flatMap((entry) => {
    const visibleStart = Math.max(start, entry.period.start_h);
    const visibleEnd = Math.min(end, entry.period.end_h);
    return visibleEnd > visibleStart
      ? [{ ...entry, key: entry.kind.id + ":" + entry.period.start_h, visibleStart, visibleEnd }]
      : [];
  }), [allSegments, end, start]);
  const byRow = useMemo(() => {
    const rows = new Map<(typeof segments)[number]["row"], typeof segments>();
    for (const segment of segments) {
      const row = rows.get(segment.row);
      if (row) row.push(segment);
      else rows.set(segment.row, [segment]);
    }
    return rows;
  }, [segments]);
  const firstCounted = segments.findIndex(({ kind }) => kind.counted);
  const chosenIndex = segments.findIndex(({ key }) => key === choice?.key);
  const selectedIndex = chosenIndex < 0 ? Math.max(0, firstCounted) : chosenIndex;
  const selected = segments[selectedIndex];
  const cursorHour = selected
    ? chosenIndex >= 0 && choice ? Math.min(selected.visibleEnd, Math.max(selected.visibleStart, choice.hour))
      : (selected.visibleStart + selected.visibleEnd) / 2
    : undefined;
  const percent = (hour: number) => ((hour - start) / width * 100) + "%";
  const exactStart = selected ? label(selected.period.start_h, true) : "";
  const exactEnd = selected ? label(selected.period.end_h, true) : "";
  const exactDuration = selected ? segmentDuration(selected.period) : "";
  const status = selected?.kind.id === "input" ? "Evidence only" : selected?.kind.counted ? "Counted" : "Not counted";
  const concurrent = selected?.kind.counted && lanes.agent
    ? secondsIn(overlapPeriods([selected.period], lanes.agent))
    : 0;
  const evidenceOutside = evidence && !showFull && allSegments.some(({ row, period }) =>
    (row === "input" || row === "outside") && (period.start_h < start || period.end_h > end));
  const missingCountedTime = countedTotal > secondsIn(spans, 0, hours) + 1;
  const missingAgentTime = lanes.agent === undefined
    || agentTotal > secondsIn(lanes.agent, 0, hours) + 1;
  const ticks = activityTicks(start, end);
  const midpoint = (start + end) / 2;
  const mobileTick = ticks.slice(1, -1).sort((a, b) => Math.abs(a - midpoint) - Math.abs(b - midpoint))[0];

  function inspectPointer(event: PointerEvent<HTMLDivElement>) {
    const box = event.currentTarget.getBoundingClientRect();
    if (!box.width || !box.height) return;
    const hour = Math.min(end, Math.max(start, start + (event.clientX - box.left) / box.width * width));
    const rowIndex = Math.floor((event.clientY - box.top) / box.height * chartRows.length);
    const row = chartRows[rowIndex];
    if (!row) return;
    const hits = byRow.get(row.id) ?? [];
    const tolerance = (event.pointerType === "touch" ? 11 : 1.5) / box.width * width;
    const match = hits.find((segment) => segment.visibleStart <= hour && hour < segment.visibleEnd)
      ?? hits.reduce<(typeof hits)[number] | undefined>((near, candidate) => {
        const distance = (hit: typeof candidate) => Math.max(hit.visibleStart - hour, hour - hit.visibleEnd, 0);
        const d = distance(candidate);
        return d <= tolerance && (!near || d < distance(near)) ? candidate : near;
      }, undefined);
    if (match) setChoice({ key: match.key, hour });
  }

  function selectIndex(index: number) {
    const next = segments[Math.max(0, Math.min(index, segments.length - 1))];
    if (next) setChoice({ key: next.key, hour: (next.visibleStart + next.visibleEnd) / 2 });
  }

  function inspectKey(event: KeyboardEvent<HTMLDivElement>) {
    const offset: Record<string, number> = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1, PageUp: 5, PageDown: -5 };
    const next = event.key === "Home" ? 0 : event.key === "End" ? segments.length - 1 : offset[event.key] ? selectedIndex + offset[event.key] : null;
    if (next === null) return;
    event.preventDefault();
    selectIndex(next);
  }

  return (
    <figure className="activity-timeline" aria-label="Activity timeline">
      <div className="activity-timeline-window">
        <div className="activity-timeline-summary">
          <span><strong>{duration(countedTotal)}</strong> counted today</span>
          <span><strong>{duration(agentTotal)}</strong> agent runtime <span className="activity-timeline-not-added">· not added</span></span>
        </div>
        {canZoom && <SegmentedControl label="Timeline range" options={rangeOptions} value={range} onChange={setRange} />}
      </div>
      {(missingCountedTime || missingAgentTime) && <p className="ui-caption activity-timeline-coverage">
        {missingCountedTime && "Some counted time has no timestamps in this report. "}
        {missingAgentTime && "Agent runtime is not fully placed on the timeline in this report."}
      </p>}
      <div className="activity-timeline-grid">
        <div className="activity-timeline-labels" aria-hidden="true">
          {chartRows.map((row) => (
            <div className="activity-timeline-label" data-activity={row.id} key={row.id}>
              <span className="activity-timeline-swatch" style={{ background: row.colour }} />
              <b>{row.label}</b>
            </div>
          ))}
        </div>
        <div
          className="activity-timeline-plot"
          role={selected ? "slider" : undefined}
          tabIndex={selected ? 0 : undefined}
          aria-label={selected ? "Inspect recorded activity segments" : undefined}
          aria-describedby={selected ? readingId : undefined}
          aria-valuemin={selected ? 1 : undefined}
          aria-valuemax={selected ? segments.length : undefined}
          aria-valuenow={selected ? selectedIndex + 1 : undefined}
          aria-valuetext={selected ? selected.kind.label + ", " + exactStart + " to " + exactEnd + ", " + exactDuration + ", " + status : undefined}
          onKeyDown={inspectKey}
          onPointerMove={(event) => { if (event.pointerType === "mouse") inspectPointer(event); }}
          onPointerUp={inspectPointer}
        >
          {ticks.slice(1, -1).map((hour) => <i className="activity-timeline-rule" key={hour} style={{ left: percent(hour) }} aria-hidden="true" />)}
          {chartRows.map((row) => (
            <div className="activity-timeline-row" key={row.id} data-activity={row.id} aria-hidden="true">
              {byRow.get(row.id)?.map((segment) => (
                <i className="activity-timeline-interval" key={segment.key} data-selected={selected?.key === segment.key || undefined}
                  style={{ left: percent(segment.visibleStart), width: ((segment.visibleEnd - segment.visibleStart) / width * 100) + "%" }} />
              ))}
            </div>
          ))}
          {cursorHour !== undefined && <i className="activity-timeline-selection" style={{ left: percent(cursorHour) }} aria-hidden="true" />}
        </div>
        <span className="activity-timeline-clock" title={timezone}>{timezone ? "Account time" : "Local time"}</span>
        <div className="activity-timeline-axis" aria-hidden="true">
          {ticks.map((hour, i) => <span key={hour} data-edge={i === 0 ? "start" : i === ticks.length - 1 ? "end" : undefined} data-intermediate={i !== 0 && i !== ticks.length - 1 && hour !== mobileTick ? true : undefined} style={{ left: percent(hour) }}>{label(hour)}</span>)}
        </div>
      </div>
      {selected ? (
        <div className="activity-timeline-reading" id={readingId}>
          <div className="activity-timeline-reading-head">
            <span className="activity-timeline-segment-time">{exactStart}–{exactEnd}</span>
            <strong>{selected.kind.label}</strong>
            <span className="activity-timeline-status" data-counted={selected.kind.counted || undefined}>{exactDuration} · {status}</span>
            {concurrent > 0 && <span className="activity-timeline-concurrent">Agent also ran for {segmentDuration({ start_h: 0, end_h: concurrent / 3600 })}</span>}
          </div>
          <p className="ui-caption activity-timeline-reason">{selected.kind.description}</p>
          <div className="activity-timeline-controls" aria-label="Browse activity segments" role="group">
            <Button size="sm" variant="ghost" aria-label="Previous segment" disabled={selectedIndex === 0} onClick={() => selectIndex(selectedIndex - 1)}><Icon name="left" /></Button>
            <Button size="sm" variant="ghost" aria-label="Next segment" disabled={selectedIndex === segments.length - 1} onClick={() => selectIndex(selectedIndex + 1)}><Icon name="right" /></Button>
          </div>
        </div>
      ) : <p className="activity-timeline-reading ui-caption">No timed activity reported in this view.</p>}
      <figcaption className="activity-timeline-footer">
        <button type="button" className="activity-timeline-evidence" aria-expanded={evidence} aria-controls={evidenceId} onClick={() => setEvidence(!evidence)}>
          <Icon name="right" /> {evidence ? "Hide tracking evidence" : "Show tracking evidence"}
        </button>
        <div id={evidenceId} hidden={!evidence} className="ui-caption activity-timeline-evidence-note">
          {lanes.input === undefined ? "Input periods are not reported." : "Input is evidence, not extra credit."}{" "}
          {lanes.outside === undefined ? "Input outside counted work needs complete timed credit data." : "The outside lane shows observed input that did not count."}{" "}
          {evidenceOutside && "Switch to Full day to see evidence outside active hours."}
        </div>
      </figcaption>
    </figure>
  );
}

// Your day, hour by hour: one column for each hour from the first counted one to the last. The line above says what is
// pointed at, focused or tapped, and the arrow keys move between the columns. Agent runtime is not drawn here.
import { useMemo, useRef, useState, type KeyboardEvent } from "react";
import { activityClock } from "../activity";
import { duration } from "../format";
import { hourly } from "../split";
import type { TodayDetail, TodaySpan } from "../types";
import { HourColumns, type HourColumn } from "../ui/HourColumns";

export function DayStrip({ spans, detail }: { spans: TodaySpan[]; detail?: TodayDetail }) {
  const { hours, label } = useMemo(() => activityClock(detail), [detail]);
  const day = useMemo(() => hourly(spans, hours), [spans, hours]);
  const buttons = useRef<(HTMLButtonElement | null)[]>([]);
  const [picked, setPicked] = useState<number | null>(null);
  const [stop, setStop] = useState(0);

  if (!day.seconds.length) return <p className="text-dim">Nothing counted has a time yet today.</p>;

  const columns: HourColumn[] = day.seconds.map((seconds, i) => {
    const from = day.lo + i;
    const start = label(from);
    const end = label(Math.min(from + 1, hours));
    // The night the clocks go back, one hour starts and ends on the same clock time.
    const range = start === end ? `${start} to ${end}, as the clocks go back` : `${start} to ${end}`;
    return { seconds, tick: start.slice(0, 2), label: `${range} · ${duration(seconds)} counted` };
  });

  function key(event: KeyboardEvent, i: number) {
    const next = event.key === "ArrowRight" ? i + 1 : event.key === "ArrowLeft" ? i - 1
      : event.key === "Home" ? 0 : event.key === "End" ? columns.length - 1 : null;
    if (next === null) return;
    event.preventDefault();
    buttons.current[Math.max(0, Math.min(columns.length - 1, next))]?.focus();
  }

  const shown = picked === null ? undefined : columns[picked];

  return (
    <div className="mb-3">
      <p className="hc-reading">{shown ? shown.label : "A full column is 60 minutes. Point at or tap an hour."}</p>
      <HourColumns
        columns={columns}
        picked={Boolean(shown)}
        column={(i) => ({
          ref: (node) => { buttons.current[i] = node; },
          tabIndex: i === Math.min(stop, columns.length - 1) ? 0 : -1,
          "data-on": shown && picked === i ? true : undefined,
          onPointerEnter: () => setPicked(i),
          // A tap's pick stays; a mouse's goes when it leaves.
          onPointerLeave: (event) => { if (event.pointerType !== "touch") setPicked(null); },
          onClick: () => setPicked(i),
          onFocus: () => { setPicked(i); setStop(i); },
          onBlur: () => setPicked(null),
          onKeyDown: (event) => key(event, i),
        })}
      />
    </div>
  );
}

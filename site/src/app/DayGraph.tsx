import { useId, useMemo, useState, type KeyboardEvent } from "react";
import { TooltipContent } from "@/components/charts/tooltip/tooltip-content";
import { clock, splitSeconds, timelineSegments, type TimelineSegment, type TimelineState } from "./day";
import { CLASSES, COLOURS, duration } from "./format";
import { STACK, type StackKey } from "./stack";
import type { Period, TodaySpan } from "./types";

const COUNTED = { key: "counted", label: "Counted", colour: COLOURS.counted } as const;
const IDLE = { key: "idle", label: "Observed idle", colour: "var(--subtle)" } as const;
const UNKNOWN = { key: "unknown", label: "Unknown", colour: "var(--card-2)" } as const;
const STATES = [...STACK, COUNTED, IDLE, UNKNOWN];
const stateInfo = (state: TimelineState) => STATES.find(({ key }) => key === state) ?? UNKNOWN;

function intervalDuration({ start_h, end_h }: Period): string {
  const seconds = (end_h - start_h) * 3600;
  const rounded = Math.round(seconds);
  if (rounded === 0) return "<1s";
  if (rounded < 60) return `${rounded}s`;
  return rounded % 60 ? `${duration(rounded)} ${rounded % 60}s` : duration(rounded);
}

const range = ({ start_h, end_h }: Period) => `${clock(start_h, true)} to ${clock(end_h, true)}`;

function contribution(slice: TimelineSegment): string {
  if (slice.counted) return `${intervalDuration(slice)} counted once · ${CLASSES[slice.counted.class].label}`;
  if (slice.state === "unknown") return "Coverage unknown";
  return "0s counted";
}

export function DayGraph({
  counted,
  agent,
  idle,
}: {
  counted: TodaySpan[];
  agent?: Period[];
  idle?: Period[];
}) {
  const descriptionId = useId();
  const { start, end, slices, totals } = useMemo(() => {
    const timeline = timelineSegments(counted, agent, idle);
    return { ...timeline, totals: splitSeconds(timeline.slices) };
  }, [counted, agent, idle]);
  const [selected, setSelected] = useState<number>();
  const [hovered, setHovered] = useState<number>();
  const [only, setOnly] = useState<StackKey | null>(null);
  const firstCounted = slices.findIndex((slice) => slice.counted !== null);
  const tabStop = Math.min(selected ?? Math.max(0, firstCounted), slices.length - 1);
  const activeIndex = Math.min(hovered ?? tabStop, slices.length - 1);
  const active = slices[activeIndex];
  const lanes = agent === undefined ? [COUNTED] : STACK;
  const ticks = [start, Math.round(start + (end - start) / 2), end].filter((tick, i, all) => all.indexOf(tick) === i);
  const laneCount = lanes.length + 1;
  const rowTemplate = `repeat(${laneCount}, 2.625rem)`;

  function selectWithKeys(event: KeyboardEvent<HTMLButtonElement>, i: number) {
    const destinations = new Map([["ArrowLeft", i - 1], ["ArrowRight", i + 1], ["Home", 0], ["End", slices.length - 1]]);
    const next = destinations.get(event.key);
    if (next === undefined) return;
    event.preventDefault();
    const target = event.currentTarget.parentElement?.querySelectorAll("button").item(Math.max(0, Math.min(next, slices.length - 1)));
    if (target instanceof HTMLButtonElement) target.focus();
  }

  return (
    <div className="grid min-w-0 gap-3">
      <p id={descriptionId} className="text-[12px] leading-5 text-dim">
        {agent === undefined
          ? "Agent periods aren't reported, so the overlap is unknown. Times are measured from local midnight."
          : "Your counted time includes overlap once. Agent-only time adds zero."}{" "}
        Counted time is an estimate of activity. It cannot establish attention or prove work.
      </p>
      {!active ? (
        <p className="grid min-h-24 place-items-center rounded-lg bg-card-2 px-4 text-center text-[13px] text-dim">
          Nothing counted yet today.
        </p>
      ) : (
        <>
          <div className="grid grid-cols-[6.5rem_minmax(0,1fr)] gap-x-2 sm:grid-cols-[11rem_minmax(0,1fr)] sm:gap-x-3">
            <div className="grid items-center" style={{ gridTemplateRows: rowTemplate }}>
              {lanes.map(({ key, label, colour }) => {
                const seconds = key === "counted" ? totals.solo + totals.together : totals[key];
                const name = (
                  <>
                    <i aria-hidden="true" className="size-2 rounded-[2px]" style={{ backgroundColor: colour }} />
                    <span className="text-[11px] leading-tight sm:text-[12px]">{label}</span>
                    <b className="col-start-2 font-mono text-[10px] leading-tight font-normal tabular-nums sm:col-start-auto sm:text-[11px]">
                      {duration(seconds)}
                    </b>
                  </>
                );
                const className = "grid content-center grid-cols-[.5rem_minmax(0,1fr)] items-center gap-x-1.5 text-left sm:grid-cols-[.5rem_minmax(0,1fr)_auto]";
                return key === "counted" ? <p key={key} className={className}>{name}</p> : (
                  <button key={key} type="button" aria-pressed={only === key} disabled={seconds === 0}
                    className={`${className} h-full rounded-sm px-1 hover:bg-line disabled:cursor-default disabled:hover:bg-transparent aria-pressed:bg-card-2`}
                    onClick={() => setOnly(only === key ? null : key)}>{name}</button>
                );
              })}
              <div className="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11px] leading-tight text-dim sm:text-[12px]">
                {slices.some((slice) => slice.state === "idle") && (
                  <span className="inline-flex items-center gap-1"><i aria-hidden="true" className="size-2 rounded-[2px] bg-subtle" />Idle</span>
                )}
                <span className="inline-flex items-center gap-1"><i aria-hidden="true" className="size-2 rounded-[2px] border border-dashed border-subtle" />Unknown</span>
              </div>
            </div>
            <div role="group" aria-label="Time intervals. Use Left and Right arrows to move between intervals." aria-describedby={descriptionId}
              className="relative grid min-w-0 rounded-md border border-line bg-background"
              style={{ gridTemplateColumns: slices.map(({ start_h, end_h }) => `minmax(0,${((end_h - start_h) / (end - start) * 100).toFixed(8)}%)`).join(" ") }}
              onPointerLeave={() => setHovered(undefined)}>
              <div aria-hidden="true" className="pointer-events-none absolute inset-0 grid" style={{ gridTemplateRows: rowTemplate }}>
                {Array.from({ length: laneCount - 1 }, (_, row) => <div key={row} className="border-b border-line" />)}
              </div>
              {slices.map((slice, i) => {
                const { label, colour } = stateInfo(slice.state);
                const row = lanes.findIndex(({ key }) => key === slice.state);
                return (
                  <button key={slice.start_h} type="button" tabIndex={tabStop === i ? 0 : -1}
                    aria-label={`${range(slice)}, ${label}, ${intervalDuration(slice)}. ${contribution(slice)}.`}
                    className="relative grid min-w-0 touch-pan-y items-center outline-none data-[active=true]:z-10 data-[active=true]:bg-line focus-visible:z-20 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-cyan"
                    data-active={activeIndex === i}
                    style={{ gridTemplateRows: rowTemplate }}
                    onPointerEnter={(event) => { if (event.pointerType === "mouse") setHovered(i); }}
                    onFocus={() => { setHovered(undefined); setSelected(i); }}
                    onClick={() => setSelected(i)}
                    onKeyDown={(event) => selectWithKeys(event, i)}>
                    {(row < 0 || only === null || only === slice.state) && (
                      <span aria-hidden="true" style={{ gridRow: row < 0 ? laneCount : row + 1, backgroundColor: colour }}
                        className={`pointer-events-none h-3.5 rounded-[2px] ${slice.state === "unknown" ? "border-y border-dashed border-subtle" : ""}`} />
                    )}
                  </button>
                );
              })}
            </div>
            <div aria-hidden="true" className="relative col-start-2 mt-1 h-4 font-mono text-[10px] text-subtle">
              {ticks.map((tick) => <span key={tick}
                className={`absolute ${tick === end ? "-translate-x-full" : tick === start ? "" : "-translate-x-1/2"}`}
                style={{ left: `${(tick - start) / (end - start) * 100}%` }}>{clock(tick)}</span>)}
            </div>
          </div>
          <div className="rounded-lg bg-chart-tooltip-background [&>div>div:first-child]:border-line-2">
            <TooltipContent title={range(active)} rows={[{
              label: stateInfo(active.state).label,
              color: stateInfo(active.state).colour,
              value: intervalDuration(active),
            }]}>
              <p className="text-[12px] text-dim">{contribution(active)}</p>
            </TooltipContent>
          </div>
          <details className="text-[12px] text-dim">
            <summary className="w-fit cursor-pointer py-1 underline decoration-line-2 underline-offset-4 pointer-coarse:min-h-10">All intervals</summary>
            <ul className="mt-1 grid gap-1">
              {slices.map((slice) => (
                <li key={slice.start_h} className="border-t border-line pt-1">
                  <span className="font-mono text-subtle">{range(slice)}</span>{" · "}
                  {stateInfo(slice.state).label} · {intervalDuration(slice)} · {contribution(slice)}
                </li>
              ))}
            </ul>
          </details>
        </>
      )}
    </div>
  );
}

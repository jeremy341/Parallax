// One day on one clock: a stacked bar per slice of time, in the three categories (see stack.tsx).
// Used by Today and, in a short form, by the landing page's sample screen, so it styles with utilities only.
import { useEffect, useMemo, useState } from "react";
import { Bar } from "@/components/charts/bar";
import { BarChart } from "@/components/charts/bar-chart";
import { BarXAxis } from "@/components/charts/bar-x-axis";
import { ChartTooltip } from "@/components/charts/tooltip";
import { clock, segments, window_h, type Segment } from "./day";
import { CLASSES, COLOURS, duration } from "./format";
import { OVERLAP_NOTE, STACK, StackLegend, ValueTicks, type StackKey } from "./stack";
import type { ClassId, Period, TodaySpan } from "./types";

/** Seconds in each of the three categories. */
export function splitSeconds(segs: Segment[]): Record<StackKey, number> {
  const hours = { solo: 0, together: 0, agentOnly: 0 };
  for (const s of segs) {
    const length = s.end_h - s.start_h;
    if (s.counted) hours[s.agent ? "together" : "solo"] += length;
    else if (s.agent) hours.agentOnly += length;
  }
  return { solo: Math.round(hours.solo * 3600), together: Math.round(hours.together * 3600), agentOnly: Math.round(hours.agentOnly * 3600) };
}

/** One slice of the day. All amounts are minutes inside the slice. */
interface Bin {
  label: string; // start time, e.g. "10:15"
  range: string; // e.g. "10:15 to 10:30"
  solo: number;
  together: number;
  agentOnly: number;
  counted: number;
  kinds: { id: ClassId; minutes: number }[];
}

function binDay(segs: Segment[], a: number, b: number, binHours: number): Bin[] {
  const count = Math.round((b - a) / binHours);
  return Array.from({ length: count }, (_, k) => {
    const start = a + k * binHours;
    const end = start + binHours;
    const bin = { label: clock(start), range: `${clock(start)} to ${clock(end)}`, solo: 0, together: 0, agentOnly: 0, counted: 0 };
    const perKind = new Map<ClassId, number>();
    for (const s of segs) {
      const minutes = Math.max(0, Math.min(s.end_h, end) - Math.max(s.start_h, start)) * 60;
      if (minutes === 0) continue;
      if (s.counted) {
        bin.counted += minutes;
        bin[s.agent ? "together" : "solo"] += minutes;
        perKind.set(s.counted.class, (perKind.get(s.counted.class) ?? 0) + minutes);
      } else if (s.agent) bin.agentOnly += minutes;
    }
    const kinds = (Object.keys(CLASSES) as ClassId[]).flatMap((id) => {
      const minutes = perKind.get(id);
      return minutes === undefined ? [] : [{ id, minutes }];
    });
    return { ...bin, kinds };
  });
}

const NARROW = "(max-width: 639.98px)";

/** 30 minutes under 640px, otherwise 15. Follows the viewport as it changes. */
function useBinMinutes(): number {
  const [minutes, setMinutes] = useState(() => (typeof window !== "undefined" && window.matchMedia(NARROW).matches ? 30 : 15));
  useEffect(() => {
    const query = window.matchMedia(NARROW);
    const onChange = () => setMinutes(query.matches ? 30 : 15);
    onChange();
    query.addEventListener("change", onChange);
    return () => query.removeEventListener("change", onChange);
  }, []);
  return minutes;
}

const minutesText = (m: number) => (m > 0 && m < 0.5 ? "<1 min" : `${Math.round(m)} min`);

function TipRow({ name, colour, minutes, indent }: { name: string; colour?: string; minutes: number; indent?: boolean }) {
  return (
    <span className={`flex items-center gap-[7px] ${indent ? "pl-[15px] text-dim" : ""}`}>
      {colour && <i className="size-2 flex-none rounded-[3px]" style={{ background: colour }} />}
      {name}
      <b className="ml-auto pl-3 font-semibold tabular-nums">{minutesText(minutes)}</b>
    </span>
  );
}

function BinTip({ bin, split }: { bin: Bin; split: boolean }) {
  return (
    <div className="grid min-w-[172px] gap-1 px-3 py-2.5 text-[12px] leading-4 text-ink">
      <p className="text-subtle">{bin.range}</p>
      {split && STACK.map((s) => <TipRow key={s.key} name={s.label} colour={s.colour} minutes={bin[s.key]} />)}
      <p className={`font-semibold ${split ? "mt-0.5 border-t border-line pt-1.5" : ""}`}>Counted: {minutesText(bin.counted)}</p>
      {bin.kinds.map((k) => (
        <TipRow key={k.id} name={CLASSES[k.id].label} minutes={k.minutes} indent />
      ))}
    </div>
  );
}

const MARGIN = { top: 8, right: 0, bottom: 28, left: 34 };

function Blank({ height, text }: { height: number; text: string }) {
  return (
    <p className="flex items-center justify-center rounded-[14px] bg-[rgba(255,255,255,.04)] px-4 text-center text-[13px] text-dim" style={{ height }}>
      {text}
    </p>
  );
}

/**
 * `agent` undefined means the agent's periods are not reported: counted time is then one amber series and is
 * not split. Each slice also carries an unseen "rest" so every column's scale is the length of the slice.
 */
export function DayGraph({ counted, agent, height = 220 }: { counted: TodaySpan[]; agent?: Period[]; height?: number }) {
  // Input is left out on purpose: input that was not counted is none of the three categories.
  const segs = useMemo(() => segments(counted, undefined, agent), [counted, agent]);
  const binMinutes = useBinMinutes();
  const [a, b] = window_h(segs);
  const bins = useMemo(() => binDay(segs, a, b, binMinutes / 60), [segs, a, b, binMinutes]);
  const [only, setOnly] = useState<StackKey | null>(null);
  const split = agent !== undefined;
  const seconds = splitSeconds(segs);

  const series: { key: StackKey | "counted"; colour: string }[] = split ? STACK : [{ key: "counted", colour: COLOURS.counted }];
  // A hidden category keeps its Bar and is drawn as zero, so the chart's series never change.
  const data = bins.map((bin) => {
    const values: Record<string, number> = {};
    for (const s of series) values[s.key] = split && only !== null && only !== s.key ? 0 : bin[s.key];
    const rest = Math.max(0, binMinutes - series.reduce((sum, s) => sum + values[s.key], 0));
    return { label: bin.label, bin, rest, ...values };
  });
  const visible = data.some((row) => binMinutes - row.rest > 0);

  const countedSeconds = seconds.solo + seconds.together;
  const description = split
    ? `Today in ${binMinutes}-minute slices. ${STACK.map((s) => `${s.label} ${duration(seconds[s.key])}`).join(", ")}.`
    : `Today in ${binMinutes}-minute slices. Counted ${duration(countedSeconds)}.`;

  return (
    <div className="grid min-w-0 gap-3">
      {split ? (
        <StackLegend seconds={seconds} only={only} onChange={setOnly} />
      ) : (
        <p className="flex items-center gap-2 text-[13px]">
          <i aria-hidden="true" className="size-2.5 flex-none rounded-[3px] bg-counted" />
          Counted
          <b className="font-semibold tabular-nums">{duration(countedSeconds)}</b>
        </p>
      )}
      {!visible ? (
        <Blank height={height} text={segs.length ? "Nothing to draw for this choice." : "Nothing counted yet today."} />
      ) : (
        <div style={{ height }} role="img" aria-label={description}>
          <BarChart data={data} xDataKey="label" aspectRatio="auto" className="h-full" stacked barGap={0.2} margin={MARGIN}>
            <ValueTicks format={(m) => `${m}m`} values={[binMinutes / 3, (binMinutes * 2) / 3, binMinutes]} />
            {series.map((s) => (
              <Bar key={s.key} dataKey={s.key} fill={s.colour} lineCap={0} fadedOpacity={0.45} />
            ))}
            <Bar dataKey="rest" fill="transparent" />
            <BarXAxis maxLabels={6} />
            <ChartTooltip showDatePill={false} showDots={false} content={({ point }) => <BinTip bin={point.bin as Bin} split={split} />} />
          </BarChart>
        </div>
      )}
      <p className="text-[12px] leading-4 text-subtle">
        Each bar is {binMinutes} minutes of the clock.{" "}
        {split ? OVERLAP_NOTE : "The server doesn't send agent periods yet, so counted time can't be split."}
      </p>
    </div>
  );
}

import { useEffect, useRef, useState } from "react";
import { curveStep } from "d3-shape";
import { Area, AreaChart } from "@/components/charts/area-chart";
import { Grid } from "@/components/charts/grid";
import { ChartTooltip } from "@/components/charts/tooltip";
import day from "@/data/day.json";
import { btn } from "../ui";
import { Tip } from "./Tip";

// The signature graph (Bklit area charts): one real day seen twice.
// Split: the agent's view and yours, one above the other. Lined up: both on one chart, with their shared time in white.
const { views, spanSeconds } = day;

// Both split charts must share one vertical scale, so each also carries an invisible series holding the common maximum.
const cap = Math.max(...views.bins.flatMap((b) => [b.agent, b.you]));
const data = views.bins.map((b, i) => ({ date: new Date(2000, 0, 1, 0, (i * views.binSeconds) / 60), index: i, cap, ...b }));

const hm = (seconds: number) => {
  const m = Math.round(seconds / 60);
  return m < 60 ? `${m}m` : `${Math.floor(m / 60)}h ${String(m % 60).padStart(2, "0")}m`;
};
const SERIES = {
  agent: { name: "Agent running", colour: "var(--cyan)" },
  you: { name: "You active", colour: "var(--magenta)" },
  both: { name: "Both at once", colour: "var(--ink)" },
} as const;
type Key = keyof typeof SERIES;

function Chart({ keys, still }: { keys: Key[]; still: boolean }) {
  return (
    <AreaChart
      data={data}
      aspectRatio="auto"
      className="h-full"
      margin={{ top: 6, right: 0, bottom: 2, left: 0 }}
      animationDuration={still ? 0 : 900}
    >
      <Grid horizontal numTicksRows={3} />
      <Area dataKey="cap" fill="transparent" fillOpacity={0} showLine={false} showHighlight={false} animate={false} />
      {keys.map((key) => (
        <Area
          key={key}
          dataKey={key}
          fill={SERIES[key].colour}
          stroke={SERIES[key].colour}
          fillOpacity={key === "both" ? 0.55 : 0.32}
          strokeWidth={2}
          curve={curveStep}
          fadeEdges={false}
          animate={!still}
        />
      ))}
      <ChartTooltip
        showDatePill={false}
        showDots={false}
        content={({ point }) => (
          <Tip
            title={`${((point.index as number) * views.binSeconds) / 3600}h in`}
            rows={keys.map((key) => ({ ...SERIES[key], minutes: Math.round(point[key] as number) }))}
          />
        )}
      />
    </AreaChart>
  );
}

export default function ViewsChart() {
  const [lined, setLined] = useState(false);
  const [still] = useState(() => matchMedia("(prefers-reduced-motion: reduce)").matches);
  const root = useRef<HTMLDivElement>(null);
  const label = `One real day. The agent was running for ${hm(views.agentSeconds)}, there was keyboard or mouse input during ${hm(views.youSeconds)}, and both happened at once for ${hm(views.bothSeconds)}.`;

  // The parallax: the pointer's distance from the middle of the card sets how far apart the two views sit.
  useEffect(() => {
    const card = root.current?.closest<HTMLElement>("[data-graph]");
    if (!card || still || !window.matchMedia("(hover: hover) and (pointer: fine)").matches) return;
    const move = (e: PointerEvent) => {
      const box = card.getBoundingClientRect();
      card.style.setProperty("--p", Math.max(-1, Math.min(1, ((e.clientX - box.left) / box.width - 0.5) * 2)).toFixed(3));
    };
    const leave = () => card.style.removeProperty("--p");
    card.addEventListener("pointermove", move);
    card.addEventListener("pointerleave", leave);
    return () => {
      card.removeEventListener("pointermove", move);
      card.removeEventListener("pointerleave", leave);
    };
  }, [still]);

  return (
    <div ref={root} className="grid min-w-0 gap-3.5">
      <div data-plot className="flex h-[220px] min-w-0 flex-col gap-2.5" role="img" aria-label={label}>
        {lined ? (
          <div className="h-full">
            <Chart keys={["agent", "you", "both"]} still={still} />
          </div>
        ) : (
          (["agent", "you"] as const).map((key) => (
            <div
              key={key}
              className={`flex min-h-0 flex-1 flex-col transition-transform duration-[450ms] ease-[cubic-bezier(.2,.8,.2,1)] motion-reduce:transform-none motion-reduce:transition-none ${key === "agent" ? "[transform:translateX(calc(var(--p,.6)*6px))]" : "[transform:translateX(calc(var(--p,.6)*-6px))]"}`}
            >
              <p className="text-[13px] leading-[18px] text-dim">{SERIES[key].name}</p>
              <div className="min-h-0 flex-1">
                <Chart keys={[key]} still={still} />
              </div>
            </div>
          ))
        )}
      </div>
      <div className="relative h-4 text-[12px] text-subtle" aria-hidden="true">
        {[0, 4, 8, 12, 16].map((h) => (
          <span key={h} className={`absolute ${h === 0 ? "" : "-translate-x-1/2"}`} style={{ left: `${((h * 3600) / spanSeconds) * 100}%` }}>{`${h}h`}</span>
        ))}
      </div>

      <dl className="mt-1 grid grid-cols-3 gap-3 max-[481px]:grid-cols-1 max-[481px]:gap-2">
        {(Object.keys(SERIES) as Key[]).map((key) => (
          <div key={key} className="max-[481px]:flex max-[481px]:items-center max-[481px]:justify-between">
            <dt className="flex items-center gap-[7px] text-[13px] text-dim">
              <i className="size-[9px] flex-none rounded-[3px]" style={{ background: SERIES[key].colour }} />
              {SERIES[key].name}
            </dt>
            <dd className="mt-[3px] text-[22px] font-bold tracking-[-.02em] max-[481px]:mt-0 max-[481px]:text-[19px]">{hm(views[`${key}Seconds`])}</dd>
          </div>
        ))}
      </dl>

      <button data-align className={`${btn} mt-1 !h-[42px] justify-self-start max-[481px]:justify-self-stretch`} type="button" aria-pressed={lined} onClick={() => setLined(!lined)}>
        {lined ? "Split apart" : "Line them up"}
      </button>
    </div>
  );
}

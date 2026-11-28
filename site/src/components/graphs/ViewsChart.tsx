import { useState } from "react";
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
  const label = `One real day. The agent was running for ${hm(views.agentSeconds)}, there was keyboard or mouse input during ${hm(views.youSeconds)}, and both happened at once for ${hm(views.bothSeconds)}.`;

  return (
    <div className="grid min-w-0 gap-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="max-w-[35em] text-[14px] text-dim">{lined ? "The overlap shows when both were recorded." : "Two recordings. The same time ruler."}</p>
        <button data-align className={`${btn} !h-[40px] !px-4 !text-[13px] max-[481px]:w-full`} type="button" aria-pressed={lined} onClick={() => setLined(!lined)}>
          {lined ? "Split apart" : "Line them up"}<span aria-hidden="true">{lined ? "↕" : "↔"}</span>
        </button>
      </div>
      <dl className="grid grid-cols-3 gap-5 max-[481px]:gap-3">
        {(Object.keys(SERIES) as Key[]).map((key) => (
          <div key={key} className="border-l-2 pl-3 max-[481px]:pl-2" style={{ borderColor: SERIES[key].colour }}>
            <dt className="text-[12px] leading-[1.4] text-dim">{SERIES[key].name}</dt>
            <dd className="mt-1 text-[clamp(18px,2.1vw,28px)] leading-tight font-semibold tracking-[-.035em]">{hm(views[`${key}Seconds`])}</dd>
          </div>
        ))}
      </dl>
      <div className="min-w-0">
        <div data-plot className="flex h-[210px] min-w-0 flex-col gap-4" role="img" aria-label={label}>
          {lined ? (
            <div className="h-full">
              <Chart keys={["agent", "you", "both"]} still={still} />
            </div>
          ) : (
            (["agent", "you"] as const).map((key) => (
              <div
                key={key}
                className="flex min-h-0 flex-1 flex-col"
              >
                <p className="font-mono text-[10px] uppercase tracking-[.08em] leading-[18px]" style={{ color: SERIES[key].colour }}>{SERIES[key].name}</p>
                <div className="min-h-0 flex-1">
                  <Chart keys={[key]} still={still} />
                </div>
              </div>
            ))
          )}
        </div>
        <div className="relative mt-3 h-4 border-t border-line pt-2 font-mono text-[11px] text-subtle" aria-hidden="true">
          {[0, 4, 8, 12, 16].map((h) => (
            <span key={h} className={`absolute ${h === 0 ? "" : "-translate-x-1/2"}`} style={{ left: `${((h * 3600) / spanSeconds) * 100}%` }}>{`${h}h`}</span>
          ))}
        </div>
      </div>
    </div>
  );
}

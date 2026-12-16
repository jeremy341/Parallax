import day from "@/data/day.json";
import Mirror, { type MirrorColumn } from "./Mirror";

// The signature graph: one real day seen twice. You above the line, the agent below it, on one scale.
const { views } = day;

const hm = (seconds: number) => {
  const m = Math.round(seconds / 60);
  return m < 60 ? `${m}m` : `${Math.floor(m / 60)}h ${String(m % 60).padStart(2, "0")}m`;
};
/** Time since the day's first counted moment: the data carries no clock times. */
const into = (seconds: number) => (seconds % 3600 === 0 ? `${seconds / 3600}h` : hm(seconds));

const columns: MirrorColumn[] = views.bins.map((bin, i) => {
  const start = i * views.binSeconds;
  return {
    tick: start % (4 * 3600) === 0 ? `${start / 3600}h` : "",
    name: `${into(start)} to ${into(start + views.binSeconds)} in`,
    up: bin.you * 60,
    both: bin.both * 60,
    down: bin.agent * 60,
  };
});

const figures = [
  { name: "You active", seconds: views.youSeconds, key: "var(--you)" },
  { name: "Agent running", seconds: views.agentSeconds, key: "var(--hatch-fill)" },
  { name: "Both at once", seconds: views.bothSeconds, key: "var(--accent-deep)" },
];

export default function ViewsChart() {
  return (
    <div className="grid min-w-0 gap-6">
      <dl className="flex flex-wrap gap-x-12 gap-y-4 max-[481px]:gap-x-6">
        {figures.map(({ name, seconds, key }) => (
          <div key={name}>
            <dt className="flex items-center gap-2 text-[13px] text-dim">
              <i aria-hidden="true" className="size-3 flex-none rounded-[3px]" style={{ background: key }} />
              {name}
            </dt>
            <dd className="mt-1 text-[clamp(24px,3.4vw,40px)] leading-none font-semibold tracking-[-.035em] tabular-nums">{hm(seconds)}</dd>
          </div>
        ))}
      </dl>
      <Mirror
        columns={columns}
        max={views.binSeconds}
        unit="half hour"
        label={`One real day. There was keyboard or mouse input during ${hm(views.youSeconds)}, the agent was running for ${hm(views.agentSeconds)}, and both happened at once for ${hm(views.bothSeconds)}.`}
      />
    </div>
  );
}

import type { Buckets } from "./types";
import { duration } from "./format";

const PARTS = [
  ["human_only_s", "You, no agent", "var(--magenta)"],
  ["human_agent_s", "You with an agent", "var(--ink)"],
  ["agent_only_s", "Agent only · excluded", "var(--cyan)"],
  ["unknown_s", "Unknown · excluded", "var(--subtle)"],
] as const;

export function BucketSummary({ buckets }: { buckets: Buckets }) {
  return <div className="grid gap-3">
    <dl className="grid grid-cols-2 gap-3 lg:grid-cols-4">
      {PARTS.map(([key, label, colour]) => <div key={key}>
        <dt className="text-[12px] text-dim">{label}</dt>
        <dd className="mt-1 text-xl font-semibold tabular-nums" style={{ color: colour }}>{duration(buckets[key])}</dd>
      </div>)}
    </dl>
    {buckets.observed_s > 0 && <div className="flex h-2 overflow-hidden rounded-full bg-card-2" role="img" aria-label="Four exclusive portions of observed time">
      {PARTS.map(([key, label, colour]) => <span key={key} title={`${label}: ${duration(buckets[key])}`} style={{ width: `${100 * buckets[key] / buckets.observed_s}%`, background: colour }} />)}
    </div>}
    <p className="ui-caption !text-subtle">Counted time includes you alone and you with an agent, once. Unknown means recorded coverage with insufficient evidence; time outside the recording is not included.</p>
  </div>;
}

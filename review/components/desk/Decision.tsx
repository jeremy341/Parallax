// A decision as it was made: the first opinion, the round before, or the final one.
import { REASON_TEXT } from "@/lib/desk/rules";
import { stamp } from "@/lib/desk/time";
import { date, hours } from "@/lib/format";
import type { Answer, Decision } from "@/lib/types";
import { Badge, type Tone } from "../ui";
import { Words } from "./parts";

const OUTCOME: Record<Decision["outcome"], [string, Tone]> = {
  approved: ["Approved", "success"], changes: ["Changes asked", "warning"], rejected: ["Not accepted", "danger"], ban: ["Ban", "danger"],
};

export function DecisionView({ decision: d, claimed, timezone, answers }: { decision: Decision; claimed: number; timezone?: string | null; answers?: Answer[] }) {
  const [label, tone] = OUTCOME[d.outcome] ?? [d.outcome, "neutral"];
  const given = answers ?? d.answers ?? [];
  return (
    <div className="flex flex-col gap-2 text-sm">
      <p className="flex flex-wrap items-center gap-2">
        <Badge tone={tone}>{label}</Badge>
        {d.approved_secs !== null && d.outcome === "approved" && <strong>{hours(d.approved_secs)} of {hours(claimed)}</strong>}
        <span className="hc-muted">{d.by ? `by ${d.by}, ` : ""}{date(d.at_ms)}</span>
      </p>
      {(d.reasons?.length ?? 0) > 0 && <p><span className="hc-muted">Reasons: </span>{d.reasons.map((r) => r.text || REASON_TEXT[r.code] || r.code).join(", ")}</p>}
      {(d.cuts?.length ?? 0) > 0 && (
        <ul>
          {d.cuts.map((c) => (
            <li key={c.start_ms}>Left out {stamp(c.start_ms, timezone)}, {hours((c.end_ms - c.start_ms) / 1000)}: {c.text || REASON_TEXT[c.reason]}</li>
          ))}
        </ul>
      )}
      {(d.checks?.length ?? 0) > 0 && <p><span className="hc-muted">Relied on: </span>{d.checks.map((c) => c.title).join(", ")}</p>}
      {d.message && <div><p className="dk-label">Message to the participant</p><Words>{d.message}</Words></div>}
      {d.note && <div><p className="dk-label">Internal note</p><Words>{d.note}</Words></div>}
      {given.length > 0 && <p><span className="hc-muted">Answers: </span>{given.map((a) => `${a.label}: ${a.value === true ? "yes" : a.value === false ? "no" : a.value}`).join(" · ")}</p>}
    </div>
  );
}

// The same person or repository elsewhere in this program.
import Link from "next/link";
import { date, hours } from "@/lib/format";
import { submissionHref } from "@/lib/nav";
import type { Workspace } from "@/lib/types";
import { STATUS } from "@/lib/status";
import { Badge, EmptyState } from "../ui";

export function OthersTab({ w }: { w: Workspace }) {
  if (!w.others.length) return <EmptyState title="Nothing else">No other submission by this person, or with this repository.</EmptyState>;
  return (
    <ul className="dk-rows">
      {w.others.map((o) => {
        const [label, tone] = STATUS[o.status] ?? [o.status, "neutral"];
        return (
          <li key={o.id} className="dk-commit">
            <Link className="hc-link dk-grow" href={submissionHref(w.program.slug, o.id)} prefetch={false}>{o.title}</Link>
            <span className="hc-muted">@{o.username} · {date(o.submitted_ms)}</span>
            {o.approved_secs !== null && <span>{hours(o.approved_secs)}</span>}
            {o.same_repo && <Badge tone="warning">Same repository</Badge>}
            <Badge tone={tone}>{label}</Badge>
          </li>
        );
      })}
    </ul>
  );
}

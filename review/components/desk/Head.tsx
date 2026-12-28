// Back to the queue and the neighbours on one line, then what this submission is.
import Link from "next/link";
import { NAV, programHref, submissionHref } from "@/lib/nav";
import { date, hours, who } from "@/lib/format";
import { queueHref } from "@/lib/queue";
import type { ListQuery, Show, Workspace } from "@/lib/types";
import { STATUS } from "@/lib/status";
import { Badge, buttonClass, Glyph } from "../ui";

export function TopRow({ w, show, narrow }: { w: Workspace; show: Show; narrow: ListQuery }) {
  const list = NAV.find((item) => item.show === (show === "mine" ? "waiting" : show));
  const around = w.around;
  const step = (id: number | null | undefined, name: "prev" | "next", label: string) =>
    id ? (
      <Link className={buttonClass("outline", true)} href={submissionHref(w.program.slug, id, show, narrow)} prefetch={false} data-shortcut={name}>{label}</Link>
    ) : (
      <span className={buttonClass("outline", true)} aria-disabled="true">{label}</span>
    );
  return (
    <nav className="dk-top" aria-label="Previous and next submission">
      <Link className="dk-back" href={queueHref(programHref(w.program.slug, list?.path), { ...narrow, show: show === "mine" ? show : undefined })}>
        <Glyph name="view-back" size={18} />
        {list?.label ?? "Queue"}
      </Link>
      <div className="flex items-center gap-2">
        {around && <span className="hc-muted text-sm whitespace-nowrap">{around.at} of {around.total}</span>}
        {step(around?.prev, "prev", "Previous")}
        {step(around?.next, "next", "Next")}
      </div>
    </nav>
  );
}

export function Head({ w, names }: { w: Workspace; names?: Record<string, string> }) {
  const [status, tone] = STATUS[w.status] ?? [w.status, "neutral"];
  return (
    <header className="dk-head">
      <h1 className="hc-title">{w.title}</h1>
      <div className="dk-tags">
        <Badge tone={tone}>{status}</Badge>
        {w.appeal && <Badge tone="warning">Appeal</Badge>}
        {w.hold && <Badge tone="warning">On hold</Badge>}
        {w.notices > 0 && <Badge tone="warning">{w.notices === 1 ? "1 flag" : `${w.notices} flags`}</Badge>}
        {w.claim && <Badge tone="accent">{w.claim.mine ? "You are reviewing" : `${w.claim.by ? who(w.claim.by, names) : "Someone"} is reviewing`}</Badge>}
        {w.banned && <Badge tone="danger">Banned</Badge>}
        {!w.connected && <Badge tone="danger">Removed the app</Badge>}
      </div>
      <p className="dk-byline">
        <strong>{w.name ?? w.username}</strong> @{w.username} · round {w.round} · sent {date(w.submitted_ms)} · {hours(w.claimed_secs)} claimed · #{w.id}
      </p>
    </header>
  );
}

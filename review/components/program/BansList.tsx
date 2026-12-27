"use client";

// Who is banned from this program, and lifting a ban.
import Link from "next/link";
import { useState } from "react";
import { liftBan } from "@/lib/actions/program-settings";
import { date, who } from "@/lib/format";
import { submissionHref } from "@/lib/nav";
import type { Ban } from "@/lib/types";
import { Confirm } from "../Confirm";
import { Badge, Card, EmptyState, Table } from "../ui";
import { Problem, useAct } from "../useAct";

export const banState = (ban: Ban, now: number) => (ban.lifted ? "Lifted" : ban.until_ms !== null && ban.until_ms <= now ? "Ended" : "Active");

export function BansList({ slug, csrf, bans, now, names }: { slug: string; csrf: string; bans: Ban[]; now: number; names?: Record<string, string> }) {
  const act = useAct();
  const [reason, setReason] = useState("");
  return (
    <div className="rv-column">
      <p className="hc-muted">A ban is from this program only. The person's Parallax account and other programs are not touched.</p>
      <Problem problem={act.problem} clear={act.clear} />
      <Card flush>
        {bans.length === 0 ? <EmptyState title="Nobody is banned.">A reviewer proposes a ban on a submission, and a lead confirms it.</EmptyState> : (
          <div className="rv-stack">
            <Table headers={["Person", "Ban", "Message and note", "Decided by", "Lift"]}>
              {bans.map((ban) => {
                const state = banState(ban, now);
                return (
                  <tr key={ban.id}>
                    <td>
                      <strong>@{ban.username}</strong>
                      {ban.submission_id !== null && <div className="text-xs"><Link className="hc-link" href={submissionHref(slug, ban.submission_id, "done")} prefetch={false}>Submission #{ban.submission_id}</Link></div>}
                    </td>
                    <td data-label="Ban">
                      <Badge tone={state === "Active" ? "danger" : "neutral"}>{state}</Badge>
                      <div className="hc-muted text-xs">From {date(ban.at_ms)}, {ban.until_ms === null ? "no end" : `until ${date(ban.until_ms)}`}</div>
                    </td>
                    <td data-label="Message">
                      <div className="rv-clip text-sm">{ban.message}</div>
                      {ban.note && <div className="rv-clip hc-muted text-xs">Note: {ban.note}</div>}
                    </td>
                    <td data-label="Decided by" className="text-sm">
                      {ban.confirmed_by ? who(ban.confirmed_by, names) : "-"}
                      {ban.proposed_by && <div className="hc-muted text-xs">Proposed by {who(ban.proposed_by, names)}</div>}
                    </td>
                    <td data-label={ban.lifted ? "Lifted" : ""}>
                      {ban.lifted ? (
                        <div className="rv-clip text-xs">{ban.lifted.by && `By ${who(ban.lifted.by, names)}, `}{date(ban.lifted.at_ms)}: {ban.lifted.reason}</div>
                      ) : state === "Active" && (
                        <Confirm label="Lift ban" name={`Lift the ban on @${ban.username}`} title={`Lift the ban on @${ban.username}?`} ask="They can send to this program again." disabled={act.busy} ready={reason.trim() !== ""}
                          onYes={() => act.run(() => liftBan(slug, { csrf, id: ban.id, reason: reason.trim() }), () => setReason(""))}>
                          <label className="hc-label">Why<textarea className="hc-textarea" rows={2} maxLength={2000} required value={reason} onChange={(e) => setReason(e.target.value)} /></label>
                        </Confirm>
                      )}
                    </td>
                  </tr>
                );
              })}
            </Table>
          </div>
        )}
      </Card>
    </div>
  );
}

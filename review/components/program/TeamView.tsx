"use client";

// Who is on the team, what each may do, and the invite links.
import Link from "next/link";
import { useState } from "react";
import { invite, leave, removeMember, setMarkers, setRole, uninvite } from "@/lib/actions/team";
import { date, who } from "@/lib/format";
import type { Marker, Role, Team } from "@/lib/types";
import { Confirm } from "../Confirm";
import { Once } from "../Copy";
import { memberHref } from "../records/ReviewerTable";
import { NOBODY_CONFIRMS, ROLE_LABEL } from "@/lib/roles";
import { Badge, Button, Callout, Card } from "../ui";
import { Problem, useAct } from "../useAct";

const MARKER_LABEL: Record<Marker, string> = { final: "Final reviewer", no_review: "Cannot review" };
const MARKERS: Record<Role, Marker[]> = { lead: ["no_review"], reviewer: ["final", "no_review"], fraud: [] };
const ROLE_OPTIONS = (Object.keys(ROLE_LABEL) as Role[]).map((role) => <option key={role} value={role}>{ROLE_LABEL[role]}</option>);

export function TeamView({ slug, program, csrf, team, lead, names, alone }: { slug: string; program: string; csrf: string; team: Team; lead: boolean; names?: Record<string, string>; alone: boolean }) {
  const act = useAct();
  const former = team.reviewed.filter((r) => !team.members.some((m) => m.username === r.username));
  return (
    <div className="rv-column rv-narrow">
      {alone && <Callout tone="warning">{NOBODY_CONFIRMS}</Callout>}
      <Problem problem={act.problem} clear={act.clear} />
      <Card>
        <h2 className="hc-heading mb-3">Members</h2>
        <ul className="rv-list">
          {team.members.map((m) => (
            <li key={m.username}>
              <div>
                {lead || m.you ? <Link className="hc-link font-semibold" href={memberHref(slug, m.username)}>{m.name ?? `@${m.username}`}</Link> : <strong>{m.name ?? `@${m.username}`}</strong>}
                {m.you && " (you)"}
                <span className="rv-sub">@{m.username} · since {date(m.since_ms)} · decided {m.decided}{m.last_ms !== null && ` · last ${date(m.last_ms)}`}</span>
                {lead && MARKERS[m.role].length > 0 ? (
                  <span className="rv-actions mt-1">
                    {MARKERS[m.role].map((marker) => (
                      <label key={marker} className="hc-check text-sm">
                        <input type="checkbox" checked={m.markers.includes(marker)} disabled={act.busy} onChange={(e) => act.run(() => setMarkers(slug, { csrf, username: m.username, markers: e.target.checked ? [...m.markers, marker] : m.markers.filter((x) => x !== marker) }))} />
                        {MARKER_LABEL[marker]}
                      </label>
                    ))}
                  </span>
                ) : m.markers.length > 0 && <span className="rv-actions mt-1">{m.markers.map((x) => <Badge key={x}>{MARKER_LABEL[x]}</Badge>)}</span>}
              </div>
              <div className="rv-actions">
                {lead && !m.you ? (
                  <select className="hc-select" aria-label={`Role of @${m.username}`} disabled={act.busy} value={m.role} onChange={(e) => act.run(() => setRole(slug, { csrf, username: m.username, role: e.target.value as Role }))}>{ROLE_OPTIONS}</select>
                ) : <Badge>{ROLE_LABEL[m.role]}</Badge>}
                {m.you ? (
                  <Confirm label="Leave" variant="danger" title="Leave the program?" ask={`You lose access to ${program}. A lead has to invite you again.`} disabled={act.busy} onYes={() => act.run(() => leave(slug, { csrf, username: m.username }))} />
                ) : lead && (
                  <Confirm label="Remove" name={`Remove @${m.username}`} variant="danger" title={`Remove ${who(m.username, names)}?`} ask="They lose access at once. Their decisions stay." disabled={act.busy} onYes={() => act.run(() => removeMember(slug, { csrf, username: m.username }))} />
                )}
              </div>
            </li>
          ))}
        </ul>
        {lead && <p className="hc-muted mt-3 text-sm">A final reviewer also does second looks and fraud reviews. Another lead changes your own role.</p>}
        {former.length > 0 && <p className="hc-muted mt-2 text-sm">No longer members: {former.map((r) => `@${r.username} decided ${r.decided}`).join(", ")}.</p>}
      </Card>
      {lead && <Invites slug={slug} csrf={csrf} team={team} names={names} />}
    </div>
  );
}

function Invites({ slug, csrf, team, names }: { slug: string; csrf: string; team: Team; names?: Record<string, string> }) {
  const act = useAct();
  const [role, setNewRole] = useState<Role>("reviewer");
  /** The link just made, with the invites there were before it: revoking any other one hides it. */
  const [link, setLink] = useState<{ url: string; before: number[] } | null>(null);
  return (
    <Card>
      <h2 className="hc-heading">Invite links</h2>
      <p className="hc-muted mb-3 text-sm">Each works once, for seven days.</p>
      <form className="rv-row" onSubmit={(e) => {
        e.preventDefault();
        act.run(() => invite(slug, { csrf, role }), ({ url }) => setLink({ url: new URL(url, window.location.origin).href, before: team.invites.map((i) => i.id) }));
      }}>
        <label className="hc-label">Role<select className="hc-select" value={role} onChange={(e) => setNewRole(e.target.value as Role)}>{ROLE_OPTIONS}</select></label>
        <Button type="submit" disabled={act.busy}>Make invite link</Button>
      </form>
      <div className="mt-3 flex flex-col gap-3">
        <Problem problem={act.problem} clear={act.clear} />
        {link && <Once title="Send this link to one person." value={link.url} onDone={() => setLink(null)} />}
        {team.invites.length > 0 && (
          <ul className="rv-list">
            {team.invites.map((i) => (
              <li key={i.id}>
                <div>{ROLE_LABEL[i.role]}<span className="rv-sub">{i.by && `Made by ${who(i.by, names)} · `}works until {date(i.expires_ms)}</span></div>
                <Confirm label="Revoke" name={`Revoke the ${ROLE_LABEL[i.role].toLowerCase()} invite that works until ${date(i.expires_ms)}`} title="Revoke this invite?" ask="The link stops working." variant="danger" disabled={act.busy}
                  onYes={() => act.run(() => uninvite(slug, { csrf, id: i.id }), () => { if (link && !link.before.includes(i.id)) setLink(null); })} />
              </li>
            ))}
          </ul>
        )}
      </div>
    </Card>
  );
}

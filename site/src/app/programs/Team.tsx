import { useState, type FormEvent } from "react";
import { Button } from "../ui/Button";
import { PageHead } from "../ui/calm";
import { programPath, useGet, write } from "./api";
import { routeHref } from "./logic";
import { go, Loaded, Once, Problem, Sure } from "./parts";
import { date, dateTime, localZone as zone } from "./time";
import type { Program, Role, Team as Data } from "./types";
import { useAction } from "./useAction";

export function Team({ program, csrf, location, refresh }: { program: Program; csrf: string; location: string; refresh: () => Promise<void> }) {
  const path = `${programPath(program.slug)}/team`;
  const [load, reload] = useGet<Data>(path);
  const { busy, error, run } = useAction();
  const lead = program.role === "lead";
  const send = (action: string, body: object) => void run(async () => {
    await write(`${path}/${action}`, csrf, body);
    reload();
    await refresh();
  });
  const leave = (username: string) => void run(async () => {
    await write(`${path}/remove`, csrf, { username });
    await refresh();
    go(routeHref(location, {}));
  });
  return (
    <Loaded load={load} retry={reload}>{(team) => {
      const decided = new Map(team.reviewed.map((r) => [r.username, r.decided]));
      const former = team.reviewed.filter((r) => !team.members.some((m) => m.username === r.username));
      return <>
        <PageHead title="Team" />
        <Problem>{error}</Problem>
        <section className="ui-widget" aria-labelledby="members-title">
          <h2 id="members-title" className="ui-widget-title">Members</h2>
          <ul className="rf-plain">
            {team.members.map((m) => (
              <li key={m.username} className="pr-row">
                <span>
                  <strong>{m.name ?? m.username}</strong>{m.you && " (you)"}
                  <span className="ui-caption block">@{m.username} · since {date(m.since_ms, zone)} · decided {decided.get(m.username) ?? 0}</span>
                </span>
                <span className="rf-actions">
                  {lead ? (
                    <select className="rf-input pr-role" name={`role-${m.username}`} aria-label={`Role of @${m.username}`} disabled={busy} value={m.role} onChange={(e) => send("role", { username: m.username, role: e.target.value })}>
                      <option value="reviewer">Reviewer</option><option value="lead">Lead</option>
                    </select>
                  ) : <span className="rf-chip">{m.role === "lead" ? "Lead" : "Reviewer"}</span>}
                  {m.you ? <Sure label="Leave" ask={`Leave ${program.name}?`} yes="Leave" disabled={busy} onYes={() => leave(m.username)} />
                    : lead && <Sure label="Remove" name={`Remove @${m.username}`} ask={`Remove @${m.username}?`} yes="Remove" disabled={busy} onYes={() => send("remove", { username: m.username })} />}
                </span>
              </li>
            ))}
          </ul>
          {former.length > 0 && <p className="ui-caption">No longer members: {former.map((r) => `@${r.username} decided ${r.decided}`).join(", ")}.</p>}
        </section>
        {lead && <Invites team={team} path={path} csrf={csrf} reload={reload} revoke={(id) => send("uninvite", { id })} busy={busy} />}
      </>;
    }}</Loaded>
  );
}

function Invites({ team, path, csrf, reload, revoke, busy }: { team: Data; path: string; csrf: string; reload: () => void; revoke: (id: number) => void; busy: boolean }) {
  const [role, setRole] = useState<Role>("reviewer");
  /** The link just made, with the invites there were before it: any other one is it. */
  const [link, setLink] = useState<{ url: string; before: number[] } | null>(null);
  const make = useAction();
  const submit = (event: FormEvent) => {
    event.preventDefault();
    void make.run(async () => {
      const { url } = await write<{ url: string }>(`${path}/invite`, csrf, { role });
      setLink({ url, before: team.invites.map((i) => i.id) });
      reload();
    });
  };
  return (
    <section className="ui-widget" aria-labelledby="invites-title">
      <div className="ui-widget-head">
        <h2 id="invites-title" className="ui-widget-title">Invite links</h2>
        <p className="ui-widget-hint">One use, seven days</p>
      </div>
      <form className="rf-add" onSubmit={submit}>
        <label className="rf-field pr-fit">Role
          <select className="rf-input" name="role" value={role} onChange={(e) => setRole(e.target.value as Role)}>
            <option value="reviewer">Reviewer</option><option value="lead">Lead</option>
          </select>
        </label>
        <Button type="submit" variant="primary" disabled={make.busy}>Make invite link</Button>
      </form>
      <Problem>{make.error}</Problem>
      {link && <Once title="Send this link to one person." value={link.url} onDone={() => setLink(null)} />}
      {team.invites.length > 0 && (
        <ul className="rf-plain">
          {team.invites.map((i, n) => (
            <li key={i.id} className="pr-row">
              <span>{i.role === "lead" ? "Lead" : "Reviewer"}<span className="ui-caption block">Made by {i.by} · works until {date(i.expires_ms, zone)}</span></span>
              <Button size="sm" variant="ghost" disabled={busy} aria-label={`Revoke invite ${n + 1}: ${i.role}, made by ${i.by}, works until ${dateTime(i.expires_ms, zone)}`}
                onClick={() => {
                  if (link && !link.before.includes(i.id)) setLink(null);
                  revoke(i.id);
                }}>Revoke</Button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

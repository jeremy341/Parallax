import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import { Gate, Shell, navigateWithinApp } from "./Shell";
import { isDemo, useLocation, useMe, type Load } from "./api";
import { Button, buttonClass } from "./ui/Button";
import { DataTable as BaseTable } from "./ui/DataTable";
import { EmptyState } from "./ui/EmptyState";
import { PageHead } from "./ui/calm";
import { StatTile } from "./ui/StatTile";
import { Widget } from "./ui/Widget";
import type { Breakdown, ReviewDay, ReviewGitHub, ReviewHome, ReviewPerson } from "./review-types";
import { Queue } from "./submit/Queue";
import { Workspace } from "./submit/Workspace";
import "./review.css";
import "./submit/review-flow.css";

const root = "/app/review/";
const peopleRoot = root + "?tab=people";
const endpoint = "/api/app/review";
const linkStyle = "font-semibold underline decoration-line underline-offset-4 hover:decoration-current";
const caption = "ui-caption leading-relaxed";
const filters = ["from", "to", "projects", "filter_by_project", "start_date", "end_date"];

function reviewHref(person: string, filter = "", github = false) {
  const q = new URLSearchParams(filter);
  q.set("person", person);
  if (github) q.set("view", "github");
  return root + "?" + q.toString();
}

function localReviewHref(person: string, legacy: string) {
  const query = legacy.split("?")[1];
  return reviewHref(person, query);
}

function AppLink({ href, children, className = linkStyle, current }: { href: string; children: ReactNode; className?: string; current?: boolean }) {
  return <a className={className} href={href} onClick={navigateWithinApp} aria-current={current ? "page" : undefined}>{children}</a>;
}

function External({ href, children }: { href?: string | null; children: ReactNode }) {
  if (href) {
    try {
      if (new URL(href).origin === "https://github.com") return <a className={linkStyle} href={href} target="_blank" rel="noopener noreferrer nofollow">{children}</a>;
    } catch { /* Non-URLs stay text. */ }
  }
  return <>{children}</>;
}

function useReview<T>(path: string, revision = 0): Load<T> {
  const [request, setRequest] = useState<{ key: string; result: Load<T> }>();
  const key = path + ":" + revision;
  useEffect(() => {
    const controller = new AbortController();
    const timeout = AbortSignal.timeout(path.includes("/github") ? 135_000 : 20_000);
    const signal = AbortSignal.any([controller.signal, timeout]);
    async function load() {
      let result: Load<T>;
      try {
        const res = await fetch(path, { credentials: "same-origin", headers: { Accept: "application/json" }, cache: "no-store", redirect: "error", signal });
        if (res.status === 401) result = { state: "signed-out" };
        else if (res.status === 404) result = { state: "missing" };
        else if (res.status === 400) result = { state: "error", message: "Check the dates in this review link or return to Review to start again." };
        else if (res.status === 429) result = { state: "error", message: "Too many review requests. Wait a moment and try again." };
        else if (!res.ok) throw new Error("Review request failed");
        else result = { state: "ready", data: await res.json() as T };
      } catch {
        result = { state: "error", message: "Review couldn't load. Refresh the page to try again." };
      }
      if (!controller.signal.aborted) setRequest({ key, result });
    }
    void load();
    return () => controller.abort();
  }, [key, path]);
  return request?.key === key ? request.result : { state: "loading" };
}

export default function ReviewPage() {
  const account = useMe();
  const location = useLocation(root);
  const query = new URL(location, "http://parallax.local").searchParams;
  const person = query.get("person");
  const submission = Number(query.get("submission")) || null;
  const github = person && query.get("view") === "github";
  const filter = new URLSearchParams([...query].filter(([name]) => filters.includes(name))).toString();
  return (
    <Shell staffPage="review" account={account}>
      <Gate load={account}>{(me) => {
        const { user, csrf } = me;
        // The sample holds no real data, so it shows the submissions side. Account review needs the server.
        const staff = !isDemo(location) && (user.role === "reviewer" || user.role === "admin");
        if (!staff && !me.reviews) return <div className="ui-widget mx-auto mt-16 max-w-[480px] text-center"><EmptyState title="Nothing here" text="This page is only available to reviewers." /></div>;
        const people = staff && (person !== null || query.get("tab") === "people");
        return (
          <div className="review-area">
            {staff && !submission && (
              <nav className="ui-segmented rf-tabs" aria-label="Review">
                <AppLink className="ui-segment" href={root} current={!people}>Submissions</AppLink>
                <AppLink className="ui-segment" href={peopleRoot} current={people}>People</AppLink>
              </nav>
            )}
            {people ? <>
              <AuditNotice />
              {person
                ? github ? <GitHubReview key={person} person={person} filter={filter} /> : <PersonReview key={person} person={person} filter={filter} csrf={csrf} />
                : <ReviewQueue />}
            </> : submission
              ? <Workspace key={submission} id={submission} csrf={csrf} account={user.username} />
              : <Queue csrf={csrf} timezone={user.timezone} />}
          </div>
        );
      }}</Gate>
    </Shell>
  );
}

function ReviewState<T>({ load, children }: { load: Load<T>; children: (data: T) => ReactNode }) {
  if (load.state === "missing" || load.state === "error") {
    return <Widget title={load.state === "missing" ? "Review unavailable" : "Couldn't open Review"}>
      <p className={caption}>{load.state === "missing" ? "This account may no longer exist, or you no longer have access." : load.message}</p>
      <AppLink className={buttonClass("quiet") + " mt-3"} href={peopleRoot}>Back to Review</AppLink>
    </Widget>;
  }
  return <Gate load={load}>{children}</Gate>;
}

function PageHeader({ title, children, back }: { title: string; children: ReactNode; back?: ReactNode }) {
  return <div className="grid gap-2">
    {back && <div className="ui-caption">{back}</div>}
    <PageHead title={title}>{children}</PageHead>
  </div>;
}

function AuditNotice() {
  return (
    <aside className="review-audit-notice" role="note" aria-label="Staff audit notice">
      <span className="review-audit-mark" aria-hidden="true">!</span>
      <div><strong>Staff access is audited.</strong><p>Views and changes on Review are recorded for accountability.</p></div>
    </aside>
  );
}

function TableHead({ labels }: { labels: string[] }) {
  return <thead><tr>{labels.map(label => <th key={label} scope="col">{label}</th>)}</tr></thead>;
}

function ReviewTable({ caption, dense, children }: { caption: string; dense?: boolean; children: ReactNode }) {
  return (
    <div className="review-table-region" role="region" aria-label={caption + ", scroll horizontally to see all columns"} tabIndex={0}>
      <p className="review-table-hint" aria-hidden="true">Scroll horizontally to see all columns.</p>
      <BaseTable caption={caption} dense={dense}>{children}</BaseTable>
    </div>
  );
}

function StatusChip({ children, context }: { children: ReactNode; context?: string }) {
  return <span className="review-status">{context && <span className="sr-only">{context}: </span>}{children}</span>;
}

function PersonLink({ handle, name, href }: { handle: string; name?: string | null; href: string }) {
  return <><AppLink href={href}>{name || "@" + handle}</AppLink>{name && <span className="ui-caption block">@{handle}</span>}</>;
}

function ReviewQueue() {
  const [input, setInput] = useState("");
  const [query, setQuery] = useState("");
  const load = useReview<ReviewHome>(endpoint + (query ? "?q=" + encodeURIComponent(query) : ""));
  function submit(event: FormEvent) { event.preventDefault(); setQuery(input.trim()); }
  return <div className="review-stack">
    <PageHeader title="People">Find an account and review how its time was counted.</PageHeader>
    <Widget title="Find someone" meta="Search by username prefix, Slack ID, Hack Club Auth ID, or email.">
      <form onSubmit={submit} className="review-form" role="search" aria-label="Find someone">
        <label className="sr-only" htmlFor="review-search">Search accounts</label>
        <input id="review-search" className="review-control flex-1" type="search" maxLength={64} value={input} onChange={e => setInput(e.target.value)} />
        <Button variant="primary" type="submit">Search</Button>
        {query && <Button onClick={() => { setInput(""); setQuery(""); }}>Clear</Button>}
      </form>
    </Widget>
    <ReviewState load={load}>{data => <>
      {query && <Widget title="Search results">
        {data.users.length ? <ReviewTable caption="Account search results">
          <TableHead labels={["Account", "Slack ID", "Trust", "Joined", "Role"]} />
          <tbody>{data.users.map(p => <tr key={p.username}><td><PersonLink handle={p.username} name={p.display_name} href={reviewHref(p.username)} /></td><td className="font-mono">{p.slack_id || "—"}</td><td><StatusChip context="Trust level">{p.trust}</StatusChip></td><td>{p.created}</td><td><StatusChip context="Role">{p.role}</StatusChip></td></tr>)}</tbody>
        </ReviewTable> : <EmptyState title="No accounts match" text="Try a shorter username prefix or an exact ID or email." />}
      </Widget>}
      <Widget title={`Most focus time in the last ${data.days} days`} meta="Signals are context for reviewers, not changes to credit or trust.">
        {data.top.length ? <ReviewTable caption="Accounts with the most focus time">
          <TableHead labels={["Account", "Counted work time", "Agent runtime", "Trust", "Signals"]} />
          <tbody>{data.top.map(p => <tr key={p.username}><td><PersonLink handle={p.username} name={p.name} href={localReviewHref(p.username, p.href)} />{!p.public && <span className="ui-caption block">Private profile</span>}</td><td className="num">{p.focus}</td><td className="num">{p.agent}</td><td><StatusChip context="Trust level">{p.trust}</StatusChip></td><td className="num"><StatusChip context="Signal count">{p.signals || "None"}</StatusChip></td></tr>)}</tbody>
        </ReviewTable> : <EmptyState title="No recent focus time" text="Search for someone to review a different date range." />}
      </Widget>
    </>}</ReviewState>
  </div>;
}

function ReviewPeople({ person }: { person: string }) {
  const load = useReview<ReviewHome>(endpoint);
  return <div className="review-people">
    <span className="review-nav-title">Recent activity</span>
    {load.state === "ready" ? <>
      {load.data.top.slice(0, 8).map(account => <AppLink key={account.username} href={localReviewHref(account.username, account.href)} className="review-person-link">
        <span>{account.name || "@" + account.username}</span>
        <span className="ui-caption">{account.username === person ? "Current review" : account.focus}</span>
      </AppLink>)}
      {!load.data.top.length && <p className="ui-caption px-3">No recent activity.</p>}
    </> : <p className="ui-caption px-3">{load.state === "loading" ? "Loading accounts…" : "Accounts unavailable."}</p>}
    <AppLink href={peopleRoot} className="review-evidence-link">Search all accounts</AppLink>
  </div>;
}

function PersonReview({ person, filter, csrf }: { person: string; filter: string; csrf: string }) {
  const location = useLocation(root);
  const [revision, setRevision] = useState(0);
  const [snapshot, setSnapshot] = useState<{ filter: string; data: ReviewPerson }>();
  const path = endpoint + "/@" + encodeURIComponent(person);
  const load = useReview<ReviewPerson>(path + (filter ? "?" + filter : ""), revision);
  useEffect(() => {
    if (load.state === "ready") setSnapshot({ filter, data: load.data });
  }, [filter, load]);
  const ready = load.state === "ready";
  useEffect(() => {
    const anchor = location.split("#", 2)[1];
    if (ready && anchor) document.getElementById(anchor)?.scrollIntoView();
  }, [location, ready]);
  const visible = load.state === "loading" && snapshot?.filter === filter ? { state: "ready" as const, data: snapshot.data } : load;
  return <ReviewState load={visible}>{p => <div className="review-stack">
    <PageHeader title={p.name} back={<AppLink href={peopleRoot}>Review</AppLink>}>
      @{p.username} · {p.role} · {p.trust} · joined {p.created} · {p.timezone}{p.slack_id && " · Slack " + p.slack_id}{!p.public && " · Private profile"}
    </PageHeader>
    <div className="review-stats">
      <StatTile label="Counted work time" value={p.official} note={p.range} colour="var(--counted)" />
      <StatTile label="Agent runtime" value={p.agent} colour="var(--agent)" />
      <StatTile label="Input seen" value={p.input} colour="var(--you)" />
      <StatTile label="Editor time" value={p.heartbeats?.[0] ?? "Not reported"} />
    </div>
    <ReviewFilter key={p.back} p={p} />
    <div className="review-detail-layout">
    <aside className="review-detail-sidebar">
    <ReviewPeople person={person} />
    <nav aria-label="Review evidence" className="review-evidence-nav">
      <span className="review-nav-title">Evidence</span>
      {[["signals", "Signals"], ["days", "Days"], ["commits", "Commits"], ["devices", "Devices"], ["trust", "Trust"], ["notes", "Notes"]].map(([id, label]) => <a key={id} href={"#" + id} className="review-evidence-link">{label}</a>)}
    </nav>
    </aside>
    <div className="review-detail-content">
    <SignalList p={p} />
    <div className="grid min-w-0 gap-3 lg:grid-cols-2">
      <BreakdownList title="Projects" username={p.username} rows={p.by_project} />
      <BreakdownList title="Kind of work" username={p.username} rows={p.by_class} />
    </div>
    <Timeline p={p} />
    <Commits p={p} />
    <Devices p={p} />
    <ReviewActions p={p} csrf={csrf} path={path} refresh={() => setRevision(n => n + 1)} />
    </div>
    </div>
  </div>}</ReviewState>;
}

function ReviewFilter({ p }: { p: ReviewPerson }) {
  const [copied, setCopied] = useState(false);
  function filter(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const data = new FormData(event.currentTarget);
    const q = new URLSearchParams();
    for (const key of ["from", "to", "projects"]) {
      const value = String(data.get(key) || "").trim();
      if (value) q.set(key, value);
    }
    const href = reviewHref(p.username, q.toString());
    if (href !== window.location.pathname + window.location.search) {
      window.history.pushState(null, "", href);
      window.dispatchEvent(new Event("parallax:navigate"));
    }
  }
  return <Widget title="Review window" meta={`Dates use ${p.timezone}. Separate multiple projects with commas.`}>
    <form className="review-form" onSubmit={filter}>
      <label>From<input className="review-control" type="date" name="from" defaultValue={p.from} required /></label>
      <label>To<input className="review-control" type="date" name="to" defaultValue={p.to} required /></label>
      <label className="flex-1">Projects<input className="review-control w-full" type="text" name="projects" defaultValue={p.projects_value} list="review-projects" placeholder="All projects" /></label>
      <datalist id="review-projects">{p.known_projects.map(project => <option key={project} value={project} />)}</datalist>
      <Button type="submit" variant="primary">Apply</Button>
    </form>
    <div className="mt-4 grid gap-2 border-t border-line pt-3">
      <p>A program asking for this window gets <strong>{p.official_secs.toLocaleString()} seconds</strong> of focus time ({p.official}).</p>
      <div className="review-api-row"><code className="font-mono text-xs break-all">{p.api_path}</code>
        <Button onClick={async () => { try { await navigator.clipboard.writeText(p.api_path); setCopied(true); } catch { setCopied(false); } }}>{copied ? "Copied" : "Copy API path"}</Button>
      </div>
      <p className={caption}>{p.not_counted} was credited {p.filtered ? "outside the project filter" : "without a project"} and does not count here. Input seen counts seconds with a valid keyboard or mouse signal on any device, not extra credited time.{p.heartbeats && ` The editor sent ${p.heartbeats[1]} heartbeats (${p.heartbeats[0]} by Hackatime's rule).`}</p>
      {p.program && <p className={caption}>This window uses the program API’s timestamps.</p>}
      {p.cut && <p className={caption}>Showing the latest {p.max_days} days, the maximum for one review.</p>}
    </div>
  </Widget>;
}

function SignalList({ p }: { p: ReviewPerson }) {
  return <div id="signals"><Widget title="Signals" meta="Patterns across all projects. Signals do not change credit or trust.">
    {p.signals.length ? <ul className="review-divided review-signal-list">
      {p.signals.map(s => <li key={s.id} className="grid gap-2 py-3" id={"sig-" + s.id}>
        <h3 className="ui-label">{s.title} <StatusChip context="Signal level">{s.level}</StatusChip></h3>
        <p className={caption}>{s.explanation}</p>
        <ul className="grid gap-1 text-sm">{s.evidence.map((e, i) => <li key={i}>{e.day && <><a href={"#d-" + e.day} className={linkStyle}>{e.day}</a>{" · "}</>}{e.text}</li>)}
          {s.more > 0 && <li className={caption}>{s.more} more</li>}
        </ul>
      </li>)}
    </ul> : <EmptyState title="No signals in this window" text="Check the activity below for more context." />}
  </Widget></div>;
}

const percentage = (v: string) => Math.min(100, Math.max(0, Number(v) || 0)) + "%";
function BreakdownList({ title, username, rows }: { title: string; username: string; rows: Breakdown[] }) {
  return <Widget title={title}>
    {rows.length ? <ul className="grid gap-3">{rows.map(r =>
      <li key={r.label} className="grid gap-1">
        <div className="flex justify-between gap-3 text-sm"><span className="min-w-0 break-words">{r.href ? <AppLink href={localReviewHref(username, r.href)}>{r.label}</AppLink> : r.label}</span><span className="shrink-0 tabular-nums">{r.time}</span></div>
        <div aria-hidden="true" className="h-1 rounded-full bg-card-2"><div className="h-full rounded-full" style={{ width: percentage(r.pct), backgroundColor: r.color || "var(--counted)" }} /></div>
      </li>)}</ul> : <EmptyState title="No focus time in this window" />}
  </Widget>;
}

function TimelineStrip({ d }: { d: ReviewDay }) {
  return <span className="review-strip" aria-hidden="true">
    {[["outside", d.outside], ["uncredited", d.muted], ["focus", d.focus], ["filtered-agent", d.agent_muted], ["agent", d.agent]].map(([kind, entries]) =>
      typeof kind === "string" && typeof entries !== "string" && entries.map((s, i) =>
        <i key={kind + i} data-kind={kind} style={{ left: percentage(s.left), width: percentage(s.width), backgroundColor: kind === "focus" ? s.color : undefined }} title={s.title} />))}
    {d.ticks.map((t, i) => <i key={i} data-kind="commit" style={{ left: percentage(t.left) }} title={t.title} />)}
  </span>;
}

function Timeline({ p }: { p: ReviewPerson }) {
  function DayHead({ d }: { d: ReviewDay }) {
    return <><span className="shrink-0 whitespace-nowrap text-xs">{d.label}</span><TimelineStrip d={d} /><span className="ui-caption shrink-0 text-right tabular-nums">{d.total}</span></>;
  }
  return <div id="days"><Widget title="Day by day" meta={`Newest first in ${p.timezone}. Open a day to see its spans and agent runs; hover a strip for timing.`}>
    <div className="review-scale" aria-hidden="true"><span>00:00</span><span>06:00</span><span>12:00</span><span>18:00</span><span>24:00</span></div>
    <div className="review-divided">
      {p.days.map(d => d.rows.length || d.agents.length ?
        <details id={d.id} key={d.id}>
          <summary className="review-day cursor-pointer rounded-lg hover:bg-card-2"><DayHead d={d} /></summary>
          {d.rows.length > 0 && <ReviewTable dense caption={`Credited spans for ${d.label}`}>
            <TableHead labels={["Start", "End", "Length", "Kind", "Project", "Rule", "Device"]} />
            <tbody>{d.rows.map((r, i) => <tr key={i}><td>{r.start}</td><td>{r.end}</td><td>{r.length}</td><td>{r.class}</td><td>{r.project}{!r.counted && " (not counted)"}</td><td><code>{r.rule}</code></td><td>{r.device}</td></tr>)}</tbody>
          </ReviewTable>}
          {d.more > 0 && <p className={caption + " my-2"}>{d.more} more spans aren't listed.</p>}
          {d.agents.length > 0 && <div className="py-3"><h3 className="ui-label mb-1">Agents ran</h3><ReviewTable dense caption={`Agent runs for ${d.label}`}>
            <TableHead labels={["Start", "End", "Length", "Project", "Device"]} />
            <tbody>{d.agents.map((r, i) => <tr key={i}><td>{r.start}</td><td>{r.end}</td><td>{r.length}</td><td>{r.project}</td><td>{r.device}</td></tr>)}</tbody>
          </ReviewTable></div>}
        </details> : <div id={d.id} key={d.id} className="review-day"><DayHead d={d} /></div>)}
    </div>
    <p className={caption + " mt-3"}>Strips show focus by kind, credited time not counted here, agent runs as the grey line along the bottom, and commits as vertical marks. A shaded region falls outside the selected window.</p>
  </Widget></div>;
}

function Diff({ add, remove }: { add: number; remove: number }) {
  return <span className="font-mono text-xs whitespace-nowrap">+{add} / −{remove}</span>;
}

function Commits({ p }: { p: ReviewPerson }) {
  return <div id="commits"><Widget title="Commits" meta="Changes seen on the account’s Parallax devices." actions={p.commits.length ? <AppLink className={buttonClass("quiet")} href={reviewHref(p.username, p.back, true)}>Check on GitHub</AppLink> : undefined}>
    <div className="review-stats mb-4">
      <StatTile label="Commits" value={p.commit_count.toLocaleString()} />
      <StatTile label="Changed lines" value={p.commit_lines.toLocaleString()} note="Added + removed" />
      <StatTile label="Commits per focus hour" value={p.per_hour?.[0] ?? "Not reported"} note={p.per_hour && p.per_hour[1] + " changed lines per hour" || undefined} />
      <StatTile label="From agent edits" value={p.agent_share?.[0] ?? "Not reported"} note={p.agent_share?.[1]} />
    </div>
    {p.commits.length ? <ul className="review-divided">{p.commits.map((c, i) =>
      <li className="grid min-w-0 gap-2 py-3" key={c.short + i}>
        <div className="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
          <span><External href={c.url}><code>{c.short}</code></External>{" "}<span className={caption}>{c.when} · {c.project}</span></span>
          <span className={caption}>{c.files} {c.files === 1 ? "file" : "files"} · <Diff add={c.added} remove={c.removed} /></span>
        </div>
        {(c.via || c.git_date || c.made_by || c.agent) && <p className={caption}>{[c.via, c.git_date && "Git date " + c.git_date, c.made_by && "Made by " + c.made_by, c.agent && `Agent edits +${c.agent[0]} / −${c.agent[1]}${c.agent[2] ? " · " + c.agent[2] : ""}`].filter(Boolean).join(" · ")}</p>}
        {c.changes.length > 0 && <details><summary className="ui-label cursor-pointer">Changed files</summary>
          <ul className="review-divided mt-2">{c.changes.map((f, j) => <li key={j} className="flex flex-wrap justify-between gap-2 py-2">
            <code className="min-w-0 text-xs break-all">{f.path}</code><span className={caption}><Diff add={f.added} remove={f.removed} />{f.agent && <> · Agent <Diff add={f.agent[0]} remove={f.agent[1]} /></>}</span>
          </li>)}</ul>
          {c.more_files > 0 && <p className={caption}>{c.more_files} more files</p>}
        </details>}
      </li>)}</ul> : <EmptyState title="No commits in this window" />}
    {p.commits_more > 0 && <p className={caption + " mt-3"}>{p.commits_more} older commits aren't listed.</p>}
  </Widget></div>;
}

function Devices({ p }: { p: ReviewPerson }) {
  return <div id="devices"><Widget title="Devices" meta={`Times use ${p.timezone}. Some devices cannot report focus or keyboard and mouse input.`}>
    {p.devices.length ? <ReviewTable caption="Review devices">
      <TableHead labels={["Device", "Focus / input", "Events", "Last seen"]} />
      <tbody>{p.devices.map((d, i) => <tr key={i}>
        <td><span className="ui-label">{d.name}</span><span className="ui-caption block">{d.os} · {d.version ? "v" + d.version : "Version unknown"}</span></td>
        <td><span>Focus: {d.focus}{d.focus_blind && " (limited)"}</span><span className="ui-caption block">Input: {d.idle}{d.idle_blind && " (limited)"}</span></td>
        <td>{d.events.toLocaleString()}<span className="ui-caption block">{d.events > 0 ? d.first + " to " + d.last : "No events yet"}</span></td>
        <td>{d.revoked ? "Disconnected " + d.revoked : d.seen}</td>
      </tr>)}</tbody>
    </ReviewTable> : <EmptyState title="No devices on this account" />}
  </Widget></div>;
}

function ReviewActions({ p, path, csrf, refresh }: { p: ReviewPerson; path: string; csrf: string; refresh: () => void }) {
  const [pending, setPending] = useState<"trust" | "notes" | null>(null);
  const [feedback, setFeedback] = useState<{ form: "trust" | "notes"; text: string; error?: boolean }>();
  async function save(event: FormEvent<HTMLFormElement>, form: "trust" | "notes") {
    event.preventDefault();
    if (pending) return;
    const target = event.currentTarget;
    const body = new URLSearchParams();
    new FormData(target).forEach((value, key) => { if (typeof value === "string") body.set(key, value.trim()); });
    if ((form === "notes" && !body.get("body")) || (form === "trust" && !body.get("reason"))) {
      setFeedback({ form, text: form === "trust" ? "Enter a reason before saving." : "Write a note before saving.", error: true });
      return;
    }
    body.set("csrf", csrf);
    setPending(form);
    setFeedback(undefined);
    try {
      const res = await fetch(path + "/" + form, { method: "POST", credentials: "same-origin", redirect: "error", signal: AbortSignal.timeout(20_000), headers: { Accept: "application/json" }, body });
      if (!res.ok) {
        const text = res.status === 401 || res.status === 403 ? "Not saved. Your permissions or session may have changed. Refresh before trying again." :
          res.status === 400 ? "Not saved. Check the text and selected trust level." : "Couldn't save. Try again in a moment.";
        setFeedback({ form, text, error: true });
        return;
      }
      target.reset();
      setFeedback({ form, text: form === "trust" ? "Trust updated." : "Note saved." });
      refresh();
    } catch {
      setFeedback({ form, text: "Couldn't confirm that it saved. Refresh the review before retrying.", error: true });
    } finally {
      setPending(null);
    }
  }
  function Status({ form }: { form: "trust" | "notes" }) {
    return <p className={caption} role={feedback?.error && feedback.form === form ? "alert" : "status"}>{feedback?.form === form ? feedback.text : ""}</p>;
  }
  return <>
    <div id="trust"><Widget title="Trust" meta={`Current level: ${p.trust}`}>
      {p.trust_locked ? <p className={caption}>{p.trust_locked}</p> :
        <form className="review-form" onSubmit={event => void save(event, "trust")}>
          <label>New level<select className="review-control" name="trust" required defaultValue=""><option value="" disabled>Select a level</option>{p.trust_options.map(t => <option key={t}>{t}</option>)}</select></label>
          <label className="flex-1">Reason<input className="review-control w-full" name="reason" type="text" required maxLength={p.reason_max} autoComplete="off" /></label>
          <Button variant="primary" type="submit" disabled={pending !== null}>{pending === "trust" ? "Saving…" : "Update trust"}</Button>
        </form>}
      <Status form="trust" />
      {p.trust_history.length ? <ol className="review-trust-history mt-3" aria-label="Trust history">{p.trust_history.map((h, i) =>
        <li key={i}>
          <span className="review-trust-marker" aria-hidden="true" />
          <div className="review-trust-entry">
            <p className="review-trust-change"><span className="sr-only">Trust changed from </span><strong>{h.from}</strong><span aria-hidden="true"> → </span><span className="sr-only"> to </span><strong>{h.to}</strong></p>
            <p className={caption}><strong>{h.actor}</strong> · <time>{h.at} UTC</time></p>
            <p className="review-trust-reason">Reason: {h.reason}</p>
          </div>
        </li>)}</ol> :
        <p className={caption + " mt-3"}>No trust changes yet.</p>}
    </Widget></div>
    <div id="notes"><Widget title="Notes" meta="Only reviewers and admins can read notes. Notes can't be edited or deleted.">
      <form className="grid justify-items-start gap-2" onSubmit={event => void save(event, "notes")}>
        <label className="grid w-full gap-1 text-sm font-medium">Add a note<textarea className="review-control resize-y" name="body" required rows={4} maxLength={p.note_max} /></label>
        <Button variant="primary" type="submit" disabled={pending !== null}>{pending === "notes" ? "Saving…" : "Add note"}</Button>
        <Status form="notes" />
      </form>
      {p.notes.length ? <ul className="review-divided mt-3">{p.notes.map((n, i) =>
        <li key={i} className="py-3"><p className={caption}>{n.author} · {n.at} UTC</p><p className="break-words whitespace-pre-wrap">{n.body}</p></li>)}</ul> :
        <p className={caption + " mt-3"}>No reviewer notes yet.</p>}
    </Widget></div>
  </>;
}

function GitHubReview({ person, filter }: { person: string; filter: string }) {
  const path = endpoint + "/@" + encodeURIComponent(person) + "/github";
  const load = useReview<ReviewGitHub>(path + (filter ? "?" + filter : ""));
  return <div className="review-stack">
    <PageHeader title="GitHub check" back={<><AppLink href={peopleRoot}>Review</AppLink>{" / "}<AppLink href={reviewHref(person, filter)}>@{person}</AppLink></>}>
      Compare commits seen by Parallax with what reached GitHub. This check doesn't change tracking or trust.
    </PageHeader>
    <ReviewState load={load}>{p => <>
      <Widget title={p.name} meta={p.range + " · " + p.timezone + (p.filtered ? " · " + p.projects_value : "")}>
        <p className={caption}>An unmatched commit may not have been pushed, may have been rewritten, or may belong to a different repository. Results are not stored.</p>
        {!p.configured && <EmptyState title="GitHub check isn't configured" text="The server needs a read-only GitHub token. Nothing was sent to GitHub." />}
        {p.configured && !p.repos.length && <EmptyState title="No GitHub repositories" text="No project active in this window has a GitHub repository." />}
        {p.repos_capped && <p className={caption + " mt-2"}>Checked the {p.max_repos} most recently active repositories.</p>}
        {p.commits_capped && <p className={caption + " mt-2"}>Checked the newest {p.max_commits} commits in the window.</p>}
      </Widget>
      {p.repos.map(r => <Widget title={r.name} key={r.name} actions={<External href={r.url}>Open repository</External>}>
        {r.error ? <EmptyState title="Couldn't read this repository" text={r.error} /> : <>
          <p className={caption + " mb-3"}>{r.matched} matched · {r.differ} different size · {r.missing} not found on GitHub</p>
          {r.rows.length ? <ReviewTable caption="Commits seen by Parallax">
            <TableHead labels={["Commit", "When", "Project", "Result", "Parallax", "GitHub"]} />
            <tbody>{r.rows.map((c, i) => <tr key={i}><td><External href={c.url}><code>{c.short}</code></External></td><td>{c.when}</td><td>{c.project}</td><td>{c.label}</td><td><Diff add={c.added} remove={c.removed} /></td><td>{c.github ? <Diff add={c.github[0]} remove={c.github[1]} /> : "—"}</td></tr>)}</tbody>
          </ReviewTable> : <EmptyState title="No device commits in this window" />}
          <h3 className="ui-label mt-5 mb-2">On GitHub but not seen by Parallax</h3>
          {r.unseen.length ? <ReviewTable caption="Extra GitHub commits">
            <TableHead labels={["Commit", "Git date", "Committer", "Changed lines"]} />
            <tbody>{r.unseen.map((c, i) => <tr key={i}><td><External href={c.url}><code>{c.short}</code></External></td><td>{c.date}</td><td>{c.who || "—"}</td><td><Diff add={c.added} remove={c.removed} /></td></tr>)}</tbody>
          </ReviewTable> : <EmptyState title="No extra default-branch commits in this window" />}
          <p className={caption + " mt-3"}>Git dates are set by committers and can fall outside the time work was actually done.{r.history_more && ` Only the newest ${p.max_history} commits were checked.`}</p>
        </>}
      </Widget>)}
    </>}</ReviewState>
  </div>;
}

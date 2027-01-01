import { useEffect, useMemo, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import { useLocation } from "../api";
import { navigateWithinApp } from "../Shell";
import { EmptyState } from "../ui/EmptyState";
import {
  ADMIN_TABS,
  beginAdminMutation,
  parseAdminDocument,
  parseNewKeyReveal,
  postAdminForm,
  requestAdminPage,
  type AdminAuditEntry,
  type AdminProgram,
  type AdminSnapshot,
  type AdminTab,
  type AdminUser,
  type NewKeyReveal,
} from "./admin-data";
import "./admin.css";

type PageLoad =
  | { state: "loading" }
  | { state: "ready"; data: AdminSnapshot }
  | { state: "error"; message: string };
type Notice = { text: string; kind: "success" | "error" } | null;
type SortKey = "username" | "trust" | "created" | "role";
type Sort = { key: SortKey; direction: "ascending" | "descending" };

const DEFAULT_SORT: Sort = { key: "username", direction: "ascending" };
const isAdminTab = (value: string | null): value is AdminTab =>
  ADMIN_TABS.some((tab) => tab.id === value);

function updateAdminUrl(tab: AdminTab, query: string) {
  const next = new URL(window.location.href);
  next.searchParams.set("tab", tab);
  if (query) next.searchParams.set("q", query);
  else next.searchParams.delete("q");
  const href = next.pathname + next.search + next.hash;
  if (href !== window.location.pathname + window.location.search + window.location.hash) {
    window.history.pushState(null, "", href);
    window.dispatchEvent(new Event("parallax:navigate"));
  }
}

async function copyText(value: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(value);
    return true;
  } catch {
    return false;
  }
}

function PanelHeading({ title, description }: { title: string; description?: string }) {
  return (
    <header className="staff-panel-heading">
      <h2>{title}</h2>
      {description && <p>{description}</p>}
    </header>
  );
}

function MetricCard({ label, value, note }: { label: string; value: string; note?: string }) {
  return (
    <article className="staff-metric">
      <p>{label}</p>
      <strong>{value}</strong>
      {note && <span>{note}</span>}
    </article>
  );
}

function AuditTime({ value }: { value: string }) {
  const date = new Date(value.replace(" ", "T") + "Z");
  if (Number.isNaN(date.getTime())) return <span>{value} UTC</span>;
  const seconds = Math.round((date.getTime() - Date.now()) / 1000);
  const divisions: [number, Intl.RelativeTimeFormatUnit][] = [
    [60, "second"], [60, "minute"], [24, "hour"], [7, "day"], [4.345, "week"], [12, "month"], [Number.POSITIVE_INFINITY, "year"],
  ];
  let amount = seconds;
  let unit: Intl.RelativeTimeFormatUnit = "second";
  for (const [limit, candidate] of divisions) {
    unit = candidate;
    if (Math.abs(amount) < limit) break;
    amount = Math.round(amount / limit);
  }
  const relative = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" }).format(amount, unit);
  const absolute = date.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short", timeZone: "UTC" }) + " UTC";
  return <time dateTime={date.toISOString()} title={absolute}><span>{relative}</span><span className="staff-time-absolute">{absolute}</span></time>;
}

function ActivityList({ entries }: { entries: AdminAuditEntry[] }) {
  return entries.length ? (
    <ol className="staff-activity-list">
      {entries.slice(0, 6).map((entry, index) => (
        <li key={entry.at + entry.actor + entry.action + index}>
          <div className="staff-activity-mark" aria-hidden="true" />
          <div className="staff-activity-copy">
            <div className="staff-activity-line">
              <span className="staff-action-chip">{entry.action}</span>
              <span>by <strong>{entry.actor}</strong></span>
              {entry.target && <span>for <strong>@{entry.target}</strong></span>}
            </div>
            <AuditTime value={entry.at} />
          </div>
        </li>
      ))}
    </ol>
  ) : <EmptyState title="No recent activity" text="Staff actions will appear here as they are recorded." />;
}

function UserActions({ user }: { user: AdminUser }) {
  const [copyState, setCopyState] = useState("");
  async function copyUsername() {
    setCopyState(await copyText(user.username) ? "Username copied." : "Clipboard access is unavailable.");
  }
  return (
    <details className="staff-actions">
      <summary aria-label={"Actions for @" + user.username}>Actions</summary>
      <div className="staff-action-list">
        <a href={"/app/review/?person=" + encodeURIComponent(user.username)} onClick={navigateWithinApp}>Review account</a>
        <a href={"/@" + encodeURIComponent(user.username)}>Open profile</a>
        <button type="button" onClick={() => void copyUsername()}>Copy username</button>
        <span className="staff-sr-only" role="status">{copyState}</span>
      </div>
    </details>
  );
}

function sortableLabel(label: string, key: SortKey, sort: Sort, onSort: (key: SortKey) => void) {
  const active = sort.key === key;
  const nextDirection = active && sort.direction === "ascending" ? "descending" : "ascending";
  return (
    <th scope="col" aria-sort={active ? sort.direction : "none"}>
      <button className="staff-sort-button" type="button" onClick={() => onSort(key)} aria-label={"Sort by " + label + " " + nextDirection}>
        {label}<span aria-hidden="true">{active ? (sort.direction === "ascending" ? " ↑" : " ↓") : ""}</span>
      </button>
    </th>
  );
}

function UsersTable({ users }: { users: AdminUser[] }) {
  const [sort, setSort] = useState<Sort>(DEFAULT_SORT);
  const [visibleCount, setVisibleCount] = useState(20);
  useEffect(() => setVisibleCount(20), [users]);
  const sorted = useMemo(() => [...users].sort((left, right) => {
    const comparison = left[sort.key].localeCompare(right[sort.key], undefined, { numeric: true, sensitivity: "base" });
    return sort.direction === "ascending" ? comparison : -comparison;
  }), [sort, users]);
  function toggleSort(key: SortKey) {
    setSort((current) => ({
      key,
      direction: current.key === key && current.direction === "ascending" ? "descending" : "ascending",
    }));
  }
  return (
    <>
      <div className="staff-table-scroll" role="region" aria-label="Search results, horizontally scrollable" tabIndex={0}>
        <p className="staff-scroll-hint" aria-hidden="true">Scroll horizontally to see all columns.</p>
        <table className="staff-table">
          <caption className="staff-sr-only">Search results. Use the column headings to sort.</caption>
          <thead><tr>
            {sortableLabel("Account", "username", sort, toggleSort)}
            <th scope="col">Slack ID</th>
            {sortableLabel("Trust", "trust", sort, toggleSort)}
            {sortableLabel("Joined", "created", sort, toggleSort)}
            {sortableLabel("Role", "role", sort, toggleSort)}
            <th scope="col"><span className="staff-sr-only">Actions</span></th>
          </tr></thead>
          <tbody>
            {sorted.slice(0, visibleCount).map((user) => (
              <tr key={user.username}>
                <th scope="row">
                  <span className="staff-account-name">@{user.username}</span>
                  {user.displayName && <span className="staff-account-secondary">{user.displayName}</span>}
                </th>
                <td className="staff-mono">{user.slackId}</td>
                <td><span className="staff-chip staff-chip-trust">Trust · {user.trust}</span></td>
                <td><time dateTime={user.created}>{user.created}</time></td>
                <td><span className="staff-chip staff-chip-role">Role · {user.role}</span></td>
                <td><UserActions user={user} /></td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className="staff-results-note">Showing {Math.min(visibleCount, users.length)} of {users.length} matches.</p>
      {visibleCount < users.length && <button className="staff-button staff-button-secondary" type="button" onClick={() => setVisibleCount((count) => Math.min(count + 20, users.length))}>Load 20 more</button>}
      {users.length === 50 && <p className="staff-results-note">The search returns up to 50 accounts. Narrow the query to see more specific matches.</p>}
    </>
  );
}

function StaffRoleRow({
  user,
  roles,
  busy,
  saving,
  onSetRole,
}: {
  user: AdminUser;
  roles: string[];
  busy: boolean;
  saving: boolean;
  onSetRole: (username: string, role: string) => void;
}) {
  const [role, setRole] = useState(user.role);
  useEffect(() => setRole(user.role), [user.role]);
  return (
    <tr>
      <th scope="row">
        <span className="staff-account-name">@{user.username}</span>
        {user.displayName && <span className="staff-account-secondary">{user.displayName}</span>}
      </th>
      <td><span className="staff-chip staff-chip-trust">Trust · {user.trust}</span></td>
      <td><time dateTime={user.created}>{user.created}</time></td>
      <td><span className="staff-chip staff-chip-role">Role · {user.role}</span></td>
      <td>
        {user.canChangeRole ? (
          <form className="staff-role-form" onSubmit={(event) => {
            event.preventDefault();
            if (role !== user.role) onSetRole(user.username, role);
          }}>
            <label className="staff-sr-only" htmlFor={"staff-role-" + user.username}>New role for @{user.username}</label>
            <select id={"staff-role-" + user.username} className="staff-control" value={role} onChange={(event) => setRole(event.currentTarget.value)} disabled={busy}>
              {roles.map((option) => <option key={option} value={option}>{option}</option>)}
            </select>
            <button className="staff-button staff-button-secondary" type="submit" disabled={busy || role === user.role}>{saving ? "Saving…" : "Set role"}</button>
          </form>
        ) : <span className="staff-account-secondary">Your account. Change access with the server CLI.</span>}
      </td>
    </tr>
  );
}

function StaffTable({ users, roles, pending, onSetRole }: {
  users: AdminUser[];
  roles: string[];
  pending: string | null;
  onSetRole: (username: string, role: string) => void;
}) {
  return users.length ? (
    <>
      <p className="staff-scroll-hint">Scroll horizontally to see all columns and role controls.</p>
      <div className="staff-table-scroll" role="region" aria-label="Staff accounts, horizontally scrollable" tabIndex={0}>
        <table className="staff-table">
          <caption className="staff-sr-only">Reviewer and administrator accounts</caption>
          <thead><tr><th scope="col">Account</th><th scope="col">Trust</th><th scope="col">Joined</th><th scope="col">Current access</th><th scope="col">Change access</th></tr></thead>
          <tbody>{users.map((user) => <StaffRoleRow key={user.username} user={user} roles={roles} busy={pending !== null} saving={pending === "role:" + user.username} onSetRole={onSetRole} />)}</tbody>
        </table>
      </div>
    </>
  ) : <EmptyState title="No staff accounts yet" text="Accounts assigned reviewer or administrator access will appear here." />;
}

function ProgramsView({ programs, csrf, pending, onCreateKey, onRevokeKey, onCreateProgram, onVerify, onAddLead }: {
  programs: AdminProgram[];
  csrf: string;
  pending: string | null;
  onCreateKey: (slug: string, name: string) => void;
  onRevokeKey: (prefix: string) => void;
  onCreateProgram: (event: FormEvent<HTMLFormElement>, csrf: string, slug: string, name: string) => void;
  onVerify: (slug: string, verified: boolean) => void;
  onAddLead: (slug: string, username: string) => void;
}) {
  const [keyNames, setKeyNames] = useState<Record<string, string>>({});
  const [newSlug, setNewSlug] = useState("");
  const [newName, setNewName] = useState("");
  return (
    <div className="staff-programs">
      <PanelHeading title="Programs" description="Any program reads the people who connected to it. Marking one verified lets it ask for review, read the whole record of people who allow that, and freeze claims; its keys also get exact times on public profiles. New keys are shown once." />
      {programs.length ? <div className="staff-program-grid">
        {programs.map((program) => <article className="staff-program-card" key={program.slug}>
          <header className="staff-program-heading">
            <div><h3>{program.name}</h3><code>{program.slug}</code></div>
            <span className="staff-chip staff-chip-neutral">{program.keys.length} {program.keys.length === 1 ? "key" : "keys"}</span>
          </header>
          <p className="staff-muted">Created {program.createdAt} UTC · {program.verified ? "Verified" : "Not verified"} · Leads: {program.leads || "none"}</p>
          <div className="staff-key-form">
            <form className="staff-key-form flex-1" onSubmit={(event) => {
              event.preventDefault();
              const form = event.currentTarget;
              onAddLead(program.slug, String(new FormData(form).get("username")).trim());
              form.reset();
            }}>
              <label className="staff-field"><span>Username of a new lead</span><input className="staff-control" name="username" type="text" maxLength={80} autoComplete="off" required /></label>
              <button className="staff-button" type="submit" disabled={pending !== null}>Add lead</button>
            </form>
            <button className="staff-button" type="button" disabled={pending !== null} onClick={() => onVerify(program.slug, !program.verified)}>{program.verified ? "Remove verification" : "Mark verified"}</button>
          </div>
          {program.keys.length ? (
            <>
              <p className="staff-scroll-hint">Scroll horizontally to see key details.</p>
            <div className="staff-table-scroll staff-key-table-scroll" role="region" aria-label={program.name + " keys, horizontally scrollable"} tabIndex={0}>
              <table className="staff-table staff-key-table">
                <caption className="staff-sr-only">Keys for {program.name}</caption>
                <thead><tr><th scope="col">Prefix</th><th scope="col">Name</th><th scope="col">Created (UTC)</th><th scope="col">Last used (UTC)</th><th scope="col">Status</th><th scope="col"><span className="staff-sr-only">Actions</span></th></tr></thead>
                <tbody>{program.keys.map((key) => <tr key={key.prefix}>
                  <th scope="row"><code>{key.prefix}</code></th><td>{key.name}</td><td>{key.createdAt}</td><td>{key.lastUsedAt}</td>
                  <td>{key.revokedAt ? <span className="staff-chip staff-chip-neutral">Revoked · {key.revokedAt}</span> : <span className="staff-chip staff-chip-active">Active</span>}</td>
                  <td>{!key.revokedAt && <button className="staff-button staff-button-danger" type="button" disabled={pending !== null} onClick={() => onRevokeKey(key.prefix)}>{pending === "revoke:" + key.prefix ? "Revoking…" : "Revoke"}</button>}</td>
                </tr>)}</tbody>
              </table>
            </div>
            </>
          ) : <p className="staff-empty-inline">No keys yet.</p>}
          <form className="staff-key-form" onSubmit={(event) => {
            event.preventDefault();
            onCreateKey(program.slug, (keyNames[program.slug] ?? "").trim());
          }}>
            <label className="staff-field">
              <span>New key name</span>
              <input className="staff-control" name="name" type="text" maxLength={80} value={keyNames[program.slug] ?? ""} onChange={(event) => setKeyNames((current) => ({ ...current, [program.slug]: event.currentTarget.value }))} placeholder="e.g. program server" />
            </label>
            <button className="staff-button staff-button-primary" type="submit" disabled={pending !== null}>{pending === "key:" + program.slug ? "Creating…" : "Create key"}</button>
          </form>
        </article>)}
      </div> : <EmptyState title="No programs yet" text="Create a program to add its first read-only integration key." />}
      <form className="staff-new-program" onSubmit={(event) => onCreateProgram(event, csrf, newSlug.trim(), newName.trim())}>
        <PanelHeading title="Create a program" description="Program slugs use lowercase letters, numbers, and hyphens." />
        <div className="staff-program-form-grid">
          <label className="staff-field"><span>Slug</span><input className="staff-control" type="text" value={newSlug} onChange={(event) => setNewSlug(event.currentTarget.value)} minLength={2} maxLength={40} pattern="[a-z0-9][a-z0-9-]{1,39}" placeholder="high-seas" autoComplete="off" required /></label>
          <label className="staff-field"><span>Name</span><input className="staff-control" type="text" value={newName} onChange={(event) => setNewName(event.currentTarget.value)} maxLength={80} placeholder="High Seas" autoComplete="off" required /></label>
          <button className="staff-button staff-button-primary" type="submit" disabled={pending !== null}>{pending === "program:create" ? "Creating…" : "Create program"}</button>
        </div>
      </form>
    </div>
  );
}

function AuditLog({ entries }: { entries: AdminAuditEntry[] }) {
  const [query, setQuery] = useState("");
  const [action, setAction] = useState("");
  const actions = useMemo(() => Array.from(new Set(entries.map((entry) => entry.action))).sort(), [entries]);
  const filtered = useMemo(() => {
    const needle = query.trim().toLocaleLowerCase();
    return entries.filter((entry) => {
      const searchable = [entry.actor, entry.action, entry.target, entry.detailText].join(" ").toLocaleLowerCase();
      return (!needle || searchable.includes(needle)) && (!action || entry.action === action);
    });
  }, [action, entries, query]);
  return (
    <div className="staff-audit">
      <PanelHeading title="Audit log" description="Staff access and changes are recorded. Detail stays collapsed until you open a row." />
      <div className="staff-audit-filters">
        <label className="staff-field staff-audit-search"><span>Filter by actor, action, target, or detail</span><input className="staff-control" type="search" value={query} onChange={(event) => setQuery(event.currentTarget.value)} /></label>
        <label className="staff-field"><span>Action</span><select className="staff-control" value={action} onChange={(event) => setAction(event.currentTarget.value)}><option value="">All actions</option>{actions.map((entry) => <option key={entry} value={entry}>{entry}</option>)}</select></label>
      </div>
      {filtered.length ? (
        <>
        <p className="staff-scroll-hint">Scroll horizontally to see all audit fields.</p>
        <div className="staff-table-scroll" role="region" aria-label="Audit log entries, horizontally scrollable" tabIndex={0}>
          <table className="staff-table staff-audit-table">
            <caption className="staff-sr-only">Filterable audit log</caption>
            <thead><tr><th scope="col">When</th><th scope="col">Actor</th><th scope="col">Action</th><th scope="col">Target</th><th scope="col">Detail</th></tr></thead>
            <tbody>{filtered.map((entry, index) => (
              <tr key={entry.at + entry.actor + entry.action + index}>
                <td><AuditTime value={entry.at} /></td>
                <td>{entry.actor}</td>
                <td><span className="staff-action-chip">{entry.action}</span></td>
                <td>{entry.target ? "@" + entry.target : "—"}</td>
                <td><details className="staff-audit-detail">
                  <summary>View detail</summary>
                  <pre>{JSON.stringify(entry.detail, null, 2) ?? entry.detailText}</pre>
                </details></td>
              </tr>
            ))}</tbody>
          </table>
        </div>
        </>
      ) : <EmptyState title={entries.length ? "No audit entries match" : "No audit entries yet"} text={entries.length ? "Change the filter or clear the action selection." : "Staff page views and changes will appear here."} />}
      <p className="staff-results-note">Showing {filtered.length} of {entries.length} recent entries.</p>
    </div>
  );
}

function AdminKeyReveal({ keyReveal, onClose }: { keyReveal: NewKeyReveal; onClose: () => void }) {
  return (
    <section className="staff-key-reveal" aria-labelledby="staff-key-title">
      <div className="staff-key-reveal-heading">
        <div><p className="staff-kicker">One-time display</p><h2 id="staff-key-title">New key for {keyReveal.program}</h2><p>The full key is only shown here. Copy it before closing this panel.</p></div>
        <button className="staff-button staff-button-secondary" type="button" onClick={onClose}>Close key panel</button>
      </div>
      <p className="staff-key-prefix">Listed in Admin as <code>{keyReveal.prefix}</code></p>
      <div className="staff-key-secret-row"><code className="staff-key-secret">{keyReveal.key}</code><CopyKeyButton value={keyReveal.key} /></div>
    </section>
  );
}

function CopyKeyButton({ value }: { value: string }) {
  const [copied, setCopied] = useState(false);
  const [failed, setFailed] = useState(false);
  async function copy() {
    const success = await copyText(value);
    setCopied(success);
    setFailed(!success);
  }
  return <div className="staff-copy-control">
    <button className="staff-button staff-button-primary" type="button" onClick={() => void copy()}>{copied ? "Copied" : "Copy key"}</button>
    <span role={failed ? "alert" : "status"}>{failed ? "Clipboard access is unavailable. Select the key text to copy it." : copied ? "Key copied." : ""}</span>
  </div>;
}

export default function AdminPage() {
  const location = useLocation("/app/admin/");
  const currentUrl = new URL(location, "http://parallax.local");
  const query = currentUrl.searchParams.get("q") ?? "";
  const requestedTab = currentUrl.searchParams.get("tab");
  const tab: AdminTab = isAdminTab(requestedTab) ? requestedTab : "overview";
  const [page, setPage] = useState<PageLoad>({ state: "loading" });
  const [revision, setRevision] = useState(0);
  const [searchInput, setSearchInput] = useState(query);
  const [notice, setNotice] = useState<Notice>(null);
  const [pending, setPending] = useState<string | null>(null);
  const activeMutations = useRef(new Set<string>());
  const [keyReveal, setKeyReveal] = useState<NewKeyReveal | null>(null);
  const skipQueryLoad = useRef<string | null>(null);
  const activeTabRef = useRef<HTMLButtonElement>(null);

  useEffect(() => setSearchInput(query), [query]);
  useEffect(() => {
    activeTabRef.current?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [tab]);
  useEffect(() => {
    if (skipQueryLoad.current === query) {
      skipQueryLoad.current = null;
      return;
    }
    const controller = new AbortController();
    let active = true;
    setPage({ state: "loading" });
    void requestAdminPage(query, controller.signal).then((data) => {
      if (active) setPage({ state: "ready", data });
    }).catch((error: unknown) => {
      if (active) setPage({ state: "error", message: error instanceof Error ? error.message : "Admin could not load." });
    });
    return () => {
      active = false;
      controller.abort();
    };
  }, [query, revision]);

  const data = page.state === "ready" ? page.data : null;
  function selectTab(nextTab: AdminTab) {
    updateAdminUrl(nextTab, query);
  }
  function handleTabKeyDown(event: KeyboardEvent<HTMLButtonElement>, index: number) {
    let nextIndex = index;
    if (event.key === "ArrowRight") nextIndex = (index + 1) % ADMIN_TABS.length;
    else if (event.key === "ArrowLeft") nextIndex = (index - 1 + ADMIN_TABS.length) % ADMIN_TABS.length;
    else if (event.key === "Home") nextIndex = 0;
    else if (event.key === "End") nextIndex = ADMIN_TABS.length - 1;
    else return;
    event.preventDefault();
    const nextTab = ADMIN_TABS[nextIndex].id;
    selectTab(nextTab);
    window.requestAnimationFrame(() => document.getElementById("admin-tab-" + nextTab)?.focus());
  }
  function submitSearch(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setNotice(null);
    updateAdminUrl("users", searchInput.trim());
  }
  async function mutate(
    endpoint: string,
    fields: Record<string, string>,
    successMessage: string,
    options?: { keyProgram?: string },
  ) {
    const pendingKey = options?.keyProgram ? "key:" + options.keyProgram
      : endpoint === "/admin/role" ? "role:" + fields.username
      : endpoint === "/admin/programs/revoke" ? "revoke:" + fields.prefix
      : endpoint === "/admin/programs" ? "program:create"
      : endpoint;
    if (!beginAdminMutation(activeMutations.current, pendingKey)) return;
    setPending(pendingKey);
    setNotice(null);
    try {
      const result = await postAdminForm(endpoint, fields);
      if (options?.keyProgram) {
        const reveal = parseNewKeyReveal(result.html, options.keyProgram);
        if (!reveal) throw new Error("The one-time key response could not be read. Do not refresh until you have checked the response.");
        setKeyReveal(reveal);
        setRevision((value) => value + 1);
        setNotice({ text: "Key created. Copy it before closing the key panel.", kind: "success" });
        return;
      }
      const refreshed = parseAdminDocument(result.html);
      setPage({ state: "ready", data: refreshed });
      const destination = new URL(result.url, window.location.href);
      const nextQuery = destination.searchParams.get("q") ?? "";
      if (nextQuery !== query) {
        skipQueryLoad.current = nextQuery;
        setSearchInput(nextQuery);
        updateAdminUrl(tab, nextQuery);
      }
      setNotice({ text: successMessage, kind: "success" });
    } catch (error) {
      setNotice({ text: error instanceof Error ? error.message : "The action could not be completed.", kind: "error" });
    } finally {
      activeMutations.current.delete(pendingKey);
      setPending(null);
    }
  }
  function changeRole(username: string, role: string) {
    const user = data?.staff.find((entry) => entry.username === username);
    if (!data || !user || !window.confirm("Change @" + username + " from " + user.role + " to " + role + "? This updates staff access immediately.")) return;
    void mutate("/admin/role", { csrf: data.csrf, username, role }, "Access updated for @" + username + ".");
  }
  function createKey(program: string, name: string) {
    if (!data) return;
    void mutate("/admin/programs/key", { csrf: data.csrf, slug: program, name }, "Key created.", { keyProgram: program });
  }
  function revokeKey(prefix: string) {
    if (!data || !window.confirm("Revoke key " + prefix + "? Requests using it will stop working immediately.")) return;
    void mutate("/admin/programs/revoke", { csrf: data.csrf, prefix }, "Program key revoked.");
  }
  function createProgram(event: FormEvent<HTMLFormElement>, csrf: string, slug: string, name: string) {
    event.preventDefault();
    if (!data) return;
    void mutate("/admin/programs", { csrf, slug, name }, "Program created.");
  }

  function verifyProgram(slug: string, verified: boolean) {
    if (!data) return;
    void mutate("/admin/programs/verify", { csrf: data.csrf, slug, verified: String(verified) }, verified ? "Program verified." : "Verification removed.");
  }
  function addLead(slug: string, username: string) {
    if (!data || !username || !window.confirm("Make @" + username + " a lead of " + slug + "?")) return;
    void mutate("/admin/programs/lead", { csrf: data.csrf, slug, username }, "Lead added.");
  }

  return (
    <section className="staff-admin" aria-labelledby="admin-title">
      <header className="page-head">
        <div className="min-w-0">
          <h1 id="admin-title" className="ui-page-title page-head-title">Admin</h1>
          <p className="page-head-note">Accounts, staff access and program integrations. Views and changes are audited.</p>
        </div>
      </header>

      <div className="staff-tabs-scroll">
        <div className="staff-tabs" role="tablist" aria-label="Admin sections">
          {ADMIN_TABS.map((item, index) => (
            <button
              className={"staff-tab" + (tab === item.id ? " is-active" : "")}
              type="button"
              role="tab"
              id={"admin-tab-" + item.id}
              ref={tab === item.id ? activeTabRef : undefined}
              aria-selected={tab === item.id}
              aria-controls="admin-tab-panel"
              tabIndex={tab === item.id ? 0 : -1}
              key={item.id}
              onClick={() => selectTab(item.id)}
              onKeyDown={(event) => handleTabKeyDown(event, index)}
            >{item.label}</button>
          ))}
        </div>
      </div>

      {notice && <p className={"staff-notice " + (notice.kind === "error" ? "is-error" : "is-success")} role={notice.kind === "error" ? "alert" : "status"}>{notice.text}</p>}
      {keyReveal && <AdminKeyReveal keyReveal={keyReveal} onClose={() => setKeyReveal(null)} />}

      <div className="staff-tab-panel" id="admin-tab-panel" role="tabpanel" aria-labelledby={"admin-tab-" + tab} tabIndex={0}>
        {page.state === "loading" && <div className="staff-loading" role="status"><span className="staff-loading-dot" aria-hidden="true" />Loading admin data…</div>}
        {page.state === "error" && <div className="staff-error" role="alert"><strong>Admin data unavailable</strong><p>{page.message}</p><button className="staff-button staff-button-secondary" type="button" onClick={() => setRevision((value) => value + 1)}>Try again</button></div>}
        {page.state === "ready" && data && tab === "overview" && (
          <div className="staff-panel-content">
            <PanelHeading title="Overview" description="A quick view of account and program activity." />
            <div className="staff-metrics">
              <MetricCard label="Accounts" value={data.overview.accounts} />
              <MetricCard label="Linked devices" value={data.overview.linkedDevices} note="Active links" />
              <MetricCard label="Seen in 7 days" value={data.overview.recentDevices} note="Active devices" />
              <MetricCard label="Programs" value={data.overview.programs} />
            </div>
            <section className="staff-card staff-recent">
              <PanelHeading title="Recent activity" description="Latest audit events across staff operations." />
              <ActivityList entries={data.audit} />
              <button className="staff-text-link" type="button" onClick={() => selectTab("audit")}>Open audit log <span aria-hidden="true">→</span></button>
            </section>
            <p className="staff-footnote">Revoked devices are excluded. Device activity is not counted work time.</p>
          </div>
        )}
        {page.state === "ready" && data && tab === "users" && (
          <div className="staff-panel-content">
            <PanelHeading title="Users" description="Search by username prefix, Slack ID, Hack Club Auth ID, or email. Results are sortable." />
            <form className="staff-search" role="search" aria-label="Search accounts" onSubmit={submitSearch}>
              <label className="staff-field"><span>Search accounts</span><input className="staff-control" type="search" maxLength={64} value={searchInput} onChange={(event) => setSearchInput(event.currentTarget.value)} placeholder="Username, Slack ID, or email" /></label>
              <button className="staff-button staff-button-primary" type="submit">Search</button>
              {query && <button className="staff-button staff-button-secondary" type="button" onClick={() => { setSearchInput(""); updateAdminUrl("users", ""); }}>Clear</button>}
            </form>
            {query ? data.users.length ? <UsersTable users={data.users} /> : <EmptyState title="No accounts match" text="Try a shorter username prefix or an exact ID or email." /> : <EmptyState title="Search for an account" text="Enter a username, Slack ID, Hack Club Auth ID, or email to open matching accounts." />}
          </div>
        )}
        {page.state === "ready" && data && tab === "staff" && (
          <div className="staff-panel-content">
            <PanelHeading title="Staff access" description="Only assign reviewer or administrator access when it is needed. Every change is recorded." />
            <StaffTable users={data.staff} roles={data.roles} pending={pending} onSetRole={changeRole} />
          </div>
        )}
        {page.state === "ready" && data && tab === "programs" && (
          <ProgramsView
            programs={data.programs}
            csrf={data.csrf}
            pending={pending}
            onCreateKey={createKey}
            onRevokeKey={revokeKey}
            onCreateProgram={createProgram}
            onVerify={verifyProgram}
            onAddLead={addLead}
          />
        )}
        {page.state === "ready" && data && tab === "audit" && <AuditLog entries={data.audit} />}
      </div>
    </section>
  );
}

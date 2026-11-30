import { useEffect, useState, type ComponentProps, type FormEvent, type ReactNode } from "react";
import { Gate, Shell } from "./Shell";
import { isDemo, useLocation, useMe } from "./api";
import { RepositoryLink } from "./project-management";
import { SettingsForm, useSettingsData, type SettingsData, type SettingsProfile } from "./settings-api";
import { Button, buttonClass } from "./ui/Button";
import { EmptyState } from "./ui/EmptyState";
import { Skeleton } from "./ui/Skeleton";
import { Widget } from "./ui/Widget";
import "./settings.css";
import "./settings-ui.css";

interface Actions { csrf: string; refresh: () => void }

const sections = [
  ["profile", "Profile"], ["tracking", "Time tracking"], ["projects", "Projects"], ["tokens", "Token stats"], ["editor", "Editor key"],
  ["devices", "Computers"], ["sessions", "Sessions"], ["export", "Your data"], ["delete", "Delete account"],
] as const;

const control = "ui-control w-full max-w-full";
const caption = "ui-caption leading-relaxed";
const plain = "grid gap-3";
const buttonRow = "flex flex-wrap items-center gap-2";
const settingRow = "grid min-w-0 gap-2 py-3 first:pt-0 last:pb-0";

function Section({ id, title, meta, children }: { id: string; title: string; meta?: string; children: ReactNode }) {
  return <div id={id} className={`settings-anchor${id === "delete" ? " settings-danger" : ""}`}><Widget title={title} meta={meta}>{children}</Widget></div>;
}

function Field({ label, children, id }: { label: string; children: ReactNode; id?: string }) {
  if (id) return <div className="grid min-w-0 gap-1.5 ui-label"><label htmlFor={id}>{label}</label>{children}</div>;
  return <label className="grid min-w-0 gap-1.5 ui-label">{label}{children}</label>;
}

function Check({ children, ...props }: ComponentProps<"input">) {
  return <label className="ui-option ui-check"><input type="checkbox" {...props} /><span>{children}</span></label>;
}

function Submit({ pending, children, quiet = false }: { pending: boolean; children: ReactNode; quiet?: boolean }) {
  return <Button type="submit" variant={quiet ? "quiet" : "primary"} disabled={pending}>
    {pending ? "Saving…" : children}
  </Button>;
}

function SignIn({ location }: { location: string }) {
  const next = new URL(location, "http://parallax.local");
  next.searchParams.delete("demo");
  return <div className="max-w-[620px]">
    <Widget title="Sign in to manage settings">
      <p className="text-dim">Your settings are only available to you.</p>
      <a className={buttonClass("primary") + " mt-3"} href={`/auth/login?next=${encodeURIComponent(next.pathname + next.search + next.hash)}`}>Sign in</a>
    </Widget>
  </div>;
}

export default function SettingsPage() {
  const account = useMe();
  const location = useLocation();
  const demo = isDemo(location);
  const { load, refresh, refreshError } = useSettingsData(!demo && account.state === "ready");
  const ready = !demo && account.state === "ready" && load.state === "ready";
  const hash = new URL(location, "http://parallax.local").hash;
  useEffect(() => {
    if (!ready || !hash) return;
    const frame = window.requestAnimationFrame(() => {
      try { document.getElementById(decodeURIComponent(hash.slice(1)))?.scrollIntoView(); } catch { /* Ignore malformed fragments. */ }
    });
    return () => window.cancelAnimationFrame(frame);
  }, [ready, hash]);
  const freshAccount = account.state === "ready" && load.state === "ready" && !demo ?
    { state: "ready" as const, data: { ...account.data, user: { ...account.data.user, ...{
      username: load.data.profile.username,
      display_name: load.data.profile.display_name || null,
      is_public: load.data.profile.is_public,
      timezone: load.data.profile.timezone,
    } } } } : account;

  return <Shell settingsPage account={freshAccount}>
    <div className="settings-page">
      <header className="settings-page-header">
        <h1 className="ui-page-title">Settings</h1>
        <p className={caption}>Manage your profile, privacy, connected computers, and data.</p>
      </header>
      {demo || account.state === "signed-out" || load.state === "signed-out" ? <SignIn location={location} /> :
        <Gate load={account}>
          {({ csrf }) => load.state === "ready" ? <Settings data={load.data} csrf={csrf} refresh={refresh} refreshError={refreshError} /> :
            load.state === "loading" ? <div className="grid gap-3" aria-busy="true"><p className="sr-only" role="status">Loading settings</p><Skeleton className="h-48" /><Skeleton className="h-36" /></div> :
            <Widget title="Couldn't open settings">
              <p className={caption}>{refreshError}</p><Button className="mt-3" onClick={refresh}>Try again</Button>
            </Widget>}
        </Gate>}
    </div>
  </Shell>;
}

function Settings({ data, csrf, refresh, refreshError }: Actions & { data: SettingsData; refreshError: string }) {
  const actions = { csrf, refresh };
  return <div className="settings-layout">
    <nav aria-label="Settings sections" className="settings-links">
      <span className="settings-nav-title">Settings</span>
      {sections.filter(([id]) => id !== "delete" || data.self_delete).map(([id, label]) =>
        <a key={id} className="settings-nav-link" href={"#" + id}>{label}</a>)}
    </nav>
    <div className="settings-content">
    {refreshError && <div className="flex flex-wrap items-center gap-2 text-sm" role="status">
      <p>The change may have saved, but the page couldn't reload your settings.</p><Button onClick={refresh}>Refresh settings</Button>
    </div>}
    <ProfileSettings data={data} {...actions} />
    <TrackingSettings key={data.profile.timezone} timezone={data.profile.timezone} data={data} {...actions} />
    <ProjectSettings data={data} {...actions} />
    <TokenSettings data={data} {...actions} />
    <EditorSettings data={data} {...actions} />
    <ComputerSettings data={data} {...actions} />
    <AccountSettings data={data} {...actions} />
    </div>
  </div>;
}


type ComparisonRule = "v8" | "v9" | "v10";
type TrackingComparison = {
  date: string;
  timezone: string;
  rule: ComparisonRule;
  counted_s: number | null;
  current_s: number | null;
  reading_review_s: number;
};

const trackingRules: Record<ComparisonRule, string> = {
  v10: "V10 · Current rule",
  v9: "V9 · Legacy estimate",
  v8: "V8 · Legacy estimate",
};

function dateInTimezone(timezone: string) {
  const parts = new Intl.DateTimeFormat("en", {
    timeZone: timezone, year: "numeric", month: "2-digit", day: "2-digit",
  }).formatToParts(new Date());
  return ["year", "month", "day"].map(key => parts.find(p => p.type === key)?.value).join("-");
}

function comparisonDuration(seconds: number | null) {
  if (seconds === null) return "No replayable activity reported";
  const total = Math.round(seconds);
  const rest = `${Math.floor(total / 60) % 60}m ${total % 60}s`;
  return total < 60 ? `${total}s` : total < 3600 ? rest : `${Math.floor(total / 3600)}h ${rest}`;
}

function TrackingSettings({ timezone, data, csrf, refresh }: Actions & { timezone: string; data: SettingsData }) {
  const today = dateInTimezone(timezone);
  const [date, setDate] = useState(today);
  const [rule, setRule] = useState<ComparisonRule>("v10");
  const [result, setResult] = useState<TrackingComparison | null>(null);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");

  async function compare(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (pending) return;
    setPending(true);
    setResult(null);
    setError("");
    try {
      const query = new URLSearchParams({ date, rule });
      const response = await fetch(`/api/app/settings/tracking-comparison?${query}`, {
        credentials: "same-origin", cache: "no-store", headers: { Accept: "application/json" },
      });
      const data = await response.json().catch(() => null);
      if (!response.ok || !data) {
        throw new Error(typeof data?.error === "string" ? data.error : "Couldn't compare right now. Try again.");
      }
      setResult(data as TrackingComparison);
    } catch (problem) {
      setError(problem instanceof Error ? problem.message : "Couldn't compare right now. Try again.");
    } finally {
      setPending(false);
    }
  }

  return <Section id="tracking" title="Time tracking" meta="V10 counts observed input plus temporary estimates for reading or thinking. Agent runtime is separate.">
    <SettingsForm action="/settings/markdown-reading" csrf={csrf} refresh={refresh} className={plain + " mb-4"}>
      {pending => <>
        <Check key={String(data.markdown_reading)} name="enabled" value="1" defaultChecked={data.markdown_reading === true} disabled={pending}>Estimate quiet Markdown reading</Check>
        <p className={caption}>Off by default. Works without a new editor extension on linked computers that can identify the foreground Markdown document. Switching off stops new evidence after the preference syncs; it does not erase old activity.</p>
        <div className={buttonRow}><Submit pending={pending}>Save reading preference</Submit></div>
      </>}
    </SettingsForm>
    <form onSubmit={compare} className={plain} aria-busy={pending}>
      <p className={caption}>Replay one day of synced activity with a different counting rule. This preview does not change your saved totals, public stats, or submitted hours.</p>
      <div className="grid gap-3 sm:grid-cols-2">
        <Field label={`Day (${timezone})`} id="tracking-comparison-day">
          <input id="tracking-comparison-day" className={control} type="date" required value={date}
            min="1970-01-01" max={today} disabled={pending}
            onChange={e => { setDate(e.target.value); setResult(null); setError(""); }} />
        </Field>
        <Field label="Counting rule for comparison" id="tracking-comparison-rule">
          <select id="tracking-comparison-rule" className={control} value={rule} disabled={pending}
            onChange={e => { setRule(e.target.value as ComparisonRule); setResult(null); setError(""); }}>
            <option value="v10">{trackingRules.v10}</option>
            <option value="v9">{trackingRules.v9}</option>
            <option value="v8">{trackingRules.v8}</option>
          </select>
        </Field>
      </div>
      <div className={buttonRow}>
        <Button type="submit" disabled={pending || !date}>{pending ? "Comparing…" : "Compare day"}</Button>
        <a className="underline underline-offset-4" href="/docs/counting-rule/">How time is counted</a>
      </div>
      {error && <p role="alert" className={caption}>{error}</p>}
      <div role="status" aria-atomic="true">
        {result && <><dl className="grid gap-2 sm:grid-cols-2">
          <div><dt className={caption}>{trackingRules[result.rule]}</dt><dd className="ui-label">{comparisonDuration(result.counted_s)}</dd></div>
          {result.rule !== "v10" && <div><dt className={caption}>{trackingRules.v10}</dt><dd className="ui-label">{comparisonDuration(result.current_s)}</dd></div>}
        </dl>
          {result.reading_review_s > 0 && <p className={caption + " mt-2"}><strong>Reading or thinking to review (temporary pilot):</strong> {comparisonDuration(result.reading_review_s)} fell outside the automatic estimate on at least one device. This is an evidence flag, not a fraud finding or a penalty.</p>}
        </>}
      </div>
    </form>
    <div className="settings-divider mt-3 grid gap-2 pt-3">
      <h3 className="ui-label">Optional browser context</h3>
      <p className={caption}>Open the Parallax extension in each browser and turn on <strong>Include documentation-tab context</strong> if you want it. It is off by default and only shares a coarse documentation label from supported sites, not URLs, titles, or page content.</p>
      <a className="underline underline-offset-4" href="/docs/privacy/#optional-documentation-context">Browser context and privacy</a>
    </div>
  </Section>;
}

function verification(profile: SettingsProfile) {
  const status = profile.verification_status;
  const label = status === "verified" ? "Verified" : status === "pending" ? "Verification pending" :
    status === "needs_submission" ? "Not verified yet" : status === "ineligible" ? "Not eligible" : status || "";
  return label ? "Hack Club Auth: " + label : "Hack Club Auth";
}

function ProfileSettings({ data: { profile: p, timezones }, csrf, refresh }: Actions & { data: SettingsData }) {
  const browserZone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const detected = p.timezone === "UTC" && browserZone && browserZone !== "UTC" && timezones.includes(browserZone) ? browserZone : undefined;
  // Remount field defaults only if the saved profile changed, not on unrelated settings refreshes.
  const formKey = JSON.stringify([p.username, p.display_name, p.timezone, p.is_public, p.show_ai_tools, p.hide_projects]);
  return <Section id="profile" title="Profile" meta={p.email ? `Signed in as ${p.username} · ${p.email}` : `Signed in as ${p.username}`}>
    <SettingsForm action="/settings/profile" csrf={csrf} refresh={refresh} className={plain}>
      {pending => <div key={formKey} className={plain}>
        <div className="grid gap-3 sm:grid-cols-2">
          <Field label="Username"><input className={control} name="username" defaultValue={p.username} required minLength={2} maxLength={32} pattern={"[a-z0-9][a-z0-9_\\-]{1,31}"} autoComplete="off" /></Field>
          <Field label="Display name"><input className={control} name="display_name" defaultValue={p.display_name} maxLength={64} /></Field>
        </div>
        <div className="grid gap-1.5 sm:max-w-[min(100%,430px)]">
          <Field label="Timezone" id="settings-timezone"><select id="settings-timezone" className={control} name="timezone" defaultValue={detected ?? p.timezone}>
            {timezones.map(tz => <option key={tz}>{tz}</option>)}
          </select></Field>
          {detected && <p className={caption}>Your browser reports {detected}. Save to use it.</p>}
        </div>
        <div className="settings-divider grid gap-1 pt-3">
          <h3 className="ui-label mb-1">Public profile</h3>
          <Check name="is_public" defaultChecked={p.is_public}>Make <code>/@{p.username}</code> public</Check>
          <Check name="show_ai_tools" defaultChecked={p.show_ai_tools}>Show AI tools on my profile</Check>
          <Check name="hide_projects" defaultChecked={p.hide_projects}>Hide projects on my profile</Check>
        </div>
        <div className={buttonRow}><Submit pending={pending}>Save profile</Submit></div>
      </div>}
    </SettingsForm>
    <p className={caption + " mt-3"}>{verification(p)}{p.slack_id && ` · Slack ${p.slack_id}`}</p>
  </Section>;
}

function ProjectSettings({ data: { projects, merge_targets }, csrf, refresh }: Actions & { data: SettingsData }) {
  return <Section id="projects" title="Projects" meta="Hide project names on your public profile or merge two names that refer to the same work. Hidden projects still count in your private totals.">
    {projects.length ? <ul className="settings-list">
      {projects.map(p => <li key={p.id} className={settingRow}>
        <div className="settings-item">
          <div className="min-w-0">
            <p className="ui-label break-words">{p.id}</p>
            <div className="flex flex-wrap gap-x-2"><RepositoryLink name={p.id} href={p.repo_url} /><span className={caption}>{p.hidden ? "Hidden on your profile" : "Not individually hidden"}</span></div>
          </div>
          <div className="flex min-w-0 flex-wrap items-start gap-2">
            {merge_targets.length > 1 && <SettingsForm action="/settings/projects/merge" csrf={csrf} refresh={refresh} className={buttonRow}>
              {pending => <>
                <input type="hidden" name="from" value={p.id} />
                <select className="ui-control settings-merge" name="into" required defaultValue="" aria-label={`Merge ${p.id} into`}>
                  <option value="" disabled>Merge into…</option>
                  {merge_targets.filter(t => t !== p.id).map(t => <option key={t}>{t}</option>)}
                </select>
                <Button size="sm" type="submit" aria-label={`Merge ${p.id}`} disabled={pending}>{pending ? "Saving…" : "Merge"}</Button>
              </>}
            </SettingsForm>}
            <SettingsForm action="/settings/projects" csrf={csrf} refresh={refresh} className={buttonRow}>
              {pending => <>
                <input type="hidden" name="project" value={p.id} />
                <input type="hidden" name="hidden" value={p.hidden ? "0" : "1"} />
                <Button size="sm" type="submit" aria-label={`${p.hidden ? "Show" : "Hide"} ${p.id}`} disabled={pending}>
                  {pending ? "Saving…" : p.hidden ? "Show" : "Hide"}
                </Button>
              </>}
            </SettingsForm>
          </div>
        </div>
        {p.merged.length > 0 && <ul className="ml-2 grid gap-2 border-l border-line pl-3">
          {p.merged.map(alias => <li key={alias} className="settings-item">
            <span className={caption + " break-words"}>{alias} merged into {p.id}</span>
            <SettingsForm action="/settings/projects/unmerge" csrf={csrf} refresh={refresh} className={buttonRow}>
              {pending => <><input type="hidden" name="alias" value={alias} /><Button size="sm" type="submit" aria-label={`Unmerge ${alias}`}>{pending ? "Saving…" : "Unmerge"}</Button></>}
            </SettingsForm>
          </li>)}
        </ul>}
      </li>)}
    </ul> : <EmptyState title="No projects yet" text="Projects appear here once a computer reports activity." />}
  </Section>;
}

function TokenSettings({ data: { tokens, token_data }, csrf, refresh }: Actions & { data: SettingsData }) {
  return <Section id="tokens" title="Token stats" meta="See how many tokens your AI tools use and what they would cost at API prices.">
    {tokens.on ? <div className={plain}>
      <SettingsForm action="/settings/tokens" csrf={csrf} refresh={refresh} className={plain}>
        {pending => <>
          <input type="hidden" name="on" value="1" />
          <Check key={String(tokens.public)} name="public" defaultChecked={tokens.public}>Show token stats on my public profile and project pages</Check>
          <div className={buttonRow}><Submit pending={pending}>Save token visibility</Submit></div>
        </>}
      </SettingsForm>
      <SettingsForm action="/settings/tokens" csrf={csrf} refresh={refresh} className="settings-divider grid gap-2 pt-3"
        confirm={data => data.has("delete") ? "Turn off token stats and permanently delete the token data Parallax already has?" : undefined}>
        {pending => <>
          <input type="hidden" name="on" value="0" />
          <Check name="delete">Also delete the token stats Parallax already has</Check>
          <div className={buttonRow}><Submit pending={pending} quiet>Turn off token stats</Submit></div>
        </>}
      </SettingsForm>
    </div> : <div className={plain}>
      <SettingsForm action="/settings/tokens" csrf={csrf} refresh={refresh} className={buttonRow}>
        {pending => <><input type="hidden" name="on" value="1" /><Submit pending={pending}>Turn on token stats</Submit></>}
      </SettingsForm>
      {token_data && <SettingsForm action="/settings/tokens" csrf={csrf} refresh={refresh} className="settings-divider flex flex-wrap items-center gap-2 pt-3"
        confirm="Permanently delete the token data Parallax already has?">
        {pending => <><input type="hidden" name="on" value="0" /><input type="hidden" name="delete" value="1" /><Submit pending={pending} quiet>Delete saved token stats</Submit></>}
      </SettingsForm>}
    </div>}
  </Section>;
}

function EditorSettings({ data: { key }, csrf, refresh }: Actions & { data: SettingsData }) {
  const [editorKey, setKey] = useState("");
  const [copyStatus, setCopyStatus] = useState("");
  useEffect(() => {
    const restored = (event: PageTransitionEvent) => {
      if (event.persisted) { setKey(""); setCopyStatus(""); }
    };
    window.addEventListener("pageshow", restored);
    return () => window.removeEventListener("pageshow", restored);
  }, []);
  const config = editorKey ? `[settings]\napi_url = ${window.location.origin}/api/hackatime/v1\napi_key = ${editorKey}` : "";
  return <Section id="editor" title="Editor key" meta="WakaTime-compatible editor plugins add language detail to your tracked time.">
    <div className={plain}>
      {editorKey ? <div id="editor-new" className="settings-anchor grid gap-2" role="region" aria-labelledby="settings-editor-key-title">
        <h3 id="settings-editor-key-title" className="ui-label">Your new editor key</h3>
        <p className={caption}>Copy it now. Parallax only keeps a hash and won’t show this key again. Add it to <code>~/.wakatime.cfg</code>. Any previous key no longer works.</p>
        <pre className="settings-code ui-scroll">{config}</pre>
        <div className={buttonRow}>
          <Button variant="primary" onClick={async () => {
            try { await navigator.clipboard.writeText(config); setCopyStatus("Copied editor configuration."); }
            catch { setCopyStatus("Couldn’t access the clipboard. Select and copy the text above."); }
          }}>Copy editor configuration</Button>
          <Button onClick={() => { setKey(""); setCopyStatus(""); }}>Done</Button>
        </div>
        {copyStatus && <p className={caption} role="status">{copyStatus}</p>}
      </div> : <>
        {key ? <p className={caption}>Current key <code>{key.prefix}…</code> · created {key.created} · last used {key.last_used}</p> : <p className={caption}>No editor key yet.</p>}
        <SettingsForm action="/settings/key" csrf={csrf} refresh={refresh} className={buttonRow}
          confirm={key ? "Make a new editor key? The previous key will stop working immediately." : undefined}
          onSaved={result => { if (result.editor_key) { setCopyStatus(""); setKey(result.editor_key); } }}>
          {pending => <Submit pending={pending}>{key ? "Make a new key" : "Create a key"}</Submit>}
        </SettingsForm>
      </>}
    </div>
  </Section>;
}

function ComputerSettings({ data: { devices }, csrf, refresh }: Actions & { data: SettingsData }) {
  return <Section id="devices" title="Computers" meta="Rename computers or unlink them to stop future uploads. Existing activity stays.">
    {devices.length ? <ul className="settings-list">
      {devices.map(d => <li key={d.id} className={settingRow}>
        <div className="settings-item">
          <div className="min-w-0">
            <p className="ui-label break-words">{d.name}{d.revoked && <span className="ui-caption ml-2">Unlinked</span>}</p>
            <p className={caption}>{d.os}{d.version && ` · v${d.version}`} · {d.last_seen}</p>
          </div>
          {!d.revoked && <div className="settings-device-actions">
            <SettingsForm action="/settings/devices/rename" csrf={csrf} refresh={refresh} className="settings-rename">
              {pending => <>
                <input type="hidden" name="device_id" value={d.id} />
                <input className={control} key={d.name} name="name" defaultValue={d.name} required maxLength={64} aria-label={`Name for ${d.name}`} />
                <Button size="sm" type="submit" disabled={pending} aria-label={`Rename ${d.name}`}>{pending ? "Saving…" : "Rename"}</Button>
              </>}
            </SettingsForm>
            <SettingsForm action="/settings/devices/revoke" csrf={csrf} refresh={refresh}
              confirm={`Unlink "${d.name}"? This computer will stop sending future activity. Past activity will be kept.`}>
              {pending => <><input type="hidden" name="device_id" value={d.id} /><Button size="sm" type="submit" disabled={pending} aria-label={`Unlink ${d.name}`}>{pending ? "Unlinking…" : "Unlink"}</Button></>}
            </SettingsForm>
          </div>}
        </div>
      </li>)}
    </ul> : <EmptyState title="No computers linked yet" text="Run parallax login on a computer to connect it." />}
  </Section>;
}

function AccountSettings({ data: { self_delete, profile }, csrf }: Actions & { data: SettingsData }) {
  const [confirm, setConfirm] = useState("");
  return <>
    <Section id="sessions" title="Sessions" meta="Sign out in this browser, or end every browser session for your account.">
      <div className={buttonRow}>
        <form method="post" action="/auth/logout"><input type="hidden" name="csrf" value={csrf} /><Button type="submit">Sign out here</Button></form>
        <form method="post" action="/auth/logout-all"><input type="hidden" name="csrf" value={csrf} /><Button variant="primary" type="submit">Sign out everywhere</Button></form>
      </div>
    </Section>
    <Section id="export" title="Your data" meta="Download a JSON file with your profile, computers, projects, tracked time, editor heartbeats, token stats, and events.">
      <a className={buttonClass("quiet")} href="/settings/export" download>Download my data</a>
    </Section>
    {self_delete && <Section id="delete" title="Delete account" meta="This immediately deletes your account, devices, events and tracked time. It can’t be undone.">
      <form className="grid max-w-[480px] gap-3" method="post" action="/settings/delete" onSubmit={e => {
        if (confirm.trim() !== profile.username) e.preventDefault();
      }}>
        <input type="hidden" name="csrf" value={csrf} />
        <Field label={`Type ${profile.username} to confirm`}><input className={control} name="confirm" value={confirm}
          onChange={e => setConfirm(e.target.value)} required autoComplete="off" /></Field>
        <div><Button type="submit" className="!text-red-200" disabled={confirm.trim() !== profile.username}>Delete my account</Button></div>
      </form>
    </Section>}
  </>;
}

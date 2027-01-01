import { useEffect, useId, useRef, useState, type ComponentProps, type FormEvent, type KeyboardEvent, type ReactNode } from "react";
import { Gate, Shell } from "./Shell";
import { ActivityLog, ApiTokenSettings, WebhookSettings } from "./AccountAccess";
import { ConnectedApps } from "./ConnectedApps";
import { HackatimeSettings } from "./HackatimeSettings";
import { SlackSettings } from "./SlackSettings";
import { SharingSettings } from "./SharingSettings";
import { ReadmeCards } from "./ReadmeCards";
import { DeleteHistory } from "./DeleteHistory";
import { SignedOut } from "./signup/SignedOut";
import { isDemo, useLocation, useMe } from "./api";
import { RepositoryLink } from "./project-management";
import { withRequestTimeout } from "./request-timeout";
import { SettingsForm, useSettingsData, type SettingsData, type SettingsProfile } from "./settings-api";
import { Button, buttonClass } from "./ui/Button";
import { EmptyState } from "./ui/EmptyState";
import { PageHead } from "./ui/calm";
import { Skeleton } from "./ui/Skeleton";
import { Widget } from "./ui/Widget";
import "./settings.css";
import "./settings-ui.css";

interface Actions { csrf: string; refresh: () => void }

const settingsGroups = [
  { label: "Account", items: [["profile", "Profile"], ["sharing", "What others see"], ["cards", "README card"], ["sessions", "Sessions"], ["activity", "Account log"]] },
  { label: "Tracking", items: [["tracking", "Time tracking"]] },
  { label: "Privacy", items: [["projects", "Projects"], ["apps", "Connected apps"], ["tokens", "Token stats"]] },
  { label: "Devices", items: [["devices", "Computers"]] },
  { label: "Integrations", items: [["editor", "Editor key"], ["hackatime", "Hackatime"], ["slack", "Slack"], ["webhooks", "Webhooks"], ["api-tokens", "API tokens"]] },
  { label: "Data", items: [["data", "Your data"], ["history", "Delete history"], ["danger", "Danger zone"]] },
] as const;

type SettingsSectionId = typeof settingsGroups[number]["items"][number][0];

const control = "ui-control w-full max-w-full";
const caption = "ui-caption leading-relaxed";
const plain = "grid gap-3";
const buttonRow = "flex flex-wrap items-center gap-2";
const settingRow = "grid min-w-0 gap-3 py-4 first:pt-0 last:pb-0";

function Section({ id, title, meta, danger = false, children }: { id: SettingsSectionId; title: string; meta: string; danger?: boolean; children: ReactNode }) {
  const titleId = `settings-${id}-title`;
  return <section id={id} aria-labelledby={titleId} className={`settings-anchor ui-widget settings-section${danger ? " settings-danger" : ""}`}>
    <header className="ui-widget-head">
      <div className="min-w-0">
        <h2 id={titleId} className="ui-widget-title">{title}</h2>
        <p className="ui-caption settings-section-meta">{meta}</p>
      </div>
    </header>
    <div className="settings-section-content">{children}</div>
  </section>;
}

function Field({ label, description, children, id }: { label: ReactNode; description?: ReactNode; children: ReactNode; id?: string }) {
  return <div className="settings-row">
    <div className="settings-row-copy">
      {id ? <label className="settings-row-label" htmlFor={id}>{label}</label> : <span className="settings-row-label">{label}</span>}
      {description && <p className={caption}>{description}</p>}
    </div>
    <div className="settings-row-control">{children}</div>
  </div>;
}

type SwitchFieldProps = Omit<ComponentProps<"input">, "type" | "role"> & { label: ReactNode; description?: ReactNode };

function SwitchField({ label, description, id, className = "", ...props }: SwitchFieldProps) {
  const generatedId = useId();
  const controlId = id ?? `settings-switch-${generatedId}`;
  const descriptionId = description ? `${controlId}-description` : undefined;
  const describedBy = [props["aria-describedby"], descriptionId].filter(Boolean).join(" ") || undefined;
  return <label className="settings-row settings-switch-row" htmlFor={controlId}>
    <span className="settings-row-copy">
      <span className="settings-row-label">{label}</span>
      {description && <span id={descriptionId} className={caption}>{description}</span>}
    </span>
    <span className="settings-switch-hit">
      <input {...props} id={controlId} className={`settings-switch-control ${className}`} type="checkbox" role="switch" aria-describedby={describedBy} />
    </span>
  </label>;
}

function Submit({ pending, children, quiet = false }: { pending: boolean; children: ReactNode; quiet?: boolean }) {
  return <Button type="submit" variant={quiet ? "quiet" : "primary"} disabled={pending}>
    {pending ? "Saving…" : children}
  </Button>;
}

function SignIn({ location }: { location: string }) {
  const next = new URL(location, "http://parallax.local");
  next.searchParams.delete("demo");
  return <SignedOut next={next.pathname + next.search + next.hash} heading="Sign in to manage settings" note="Your settings are only available to you." />;
}

export default function SettingsPage() {
  const account = useMe();
  const location = useLocation();
  const demo = isDemo(location);
  const { load, refresh, refreshError } = useSettingsData(!demo && account.state === "ready");
  const ready = account.state === "ready" && load.state === "ready";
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
      <PageHead title="Settings">Your profile, privacy, connected computers and data.</PageHead>
      {account.state === "signed-out" || load.state === "signed-out" ? <SignIn location={location} /> :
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
  // On sample data nothing is sent: the plain forms (sign out, delete) are stopped here, the others say so.
  return <div className="settings-layout" onSubmit={isDemo() ? event => event.preventDefault() : undefined}>
    <SettingsNavigation />
    <div className="settings-content">
    {refreshError && <div className="flex flex-wrap items-center gap-2 text-sm" role="status">
      <p>The change may have saved, but the page couldn't reload your settings.</p><Button onClick={refresh}>Refresh settings</Button>
    </div>}
    <ProfileSettings data={data} {...actions} />
    <Section id="sharing" title="What others see" meta="Choose what your public profile shows. Changes are saved at once.">
      <SharingSettings csrf={csrf} username={data.profile.username} isPublic={data.profile.is_public} />
    </Section>
    <Section id="cards" title="README card" meta="A small picture of your coding time for a GitHub profile or project page.">
      <ReadmeCards username={data.profile.username} isPublic={data.profile.is_public} />
    </Section>
    <SessionSettings csrf={csrf} />
    <TrackingSettings key={data.profile.timezone} timezone={data.profile.timezone} data={data} {...actions} />
    <ProjectSettings data={data} {...actions} />
    <Section id="apps" title="Connected apps" meta="Programs you have connected, and what each may read. Removing one stops it at once.">
      <ConnectedApps csrf={csrf} timezone={data.profile.timezone} />
    </Section>
    <TokenSettings data={data} {...actions} />
    <ComputerSettings data={data} {...actions} />
    <EditorSettings data={data} {...actions} />
    <Section id="hackatime" title="Hackatime" meta="Bring in your Hackatime figures, or send your counted time there.">
      <HackatimeSettings csrf={csrf} />
    </Section>
    <Section id="slack" title="Slack" meta="Ask Slack for today's time and your goals.">
      <SlackSettings csrf={csrf} />
    </Section>
    <Section id="webhooks" title="Webhooks" meta="Have Parallax tell an address of yours, such as your own bot, when something happens on your account.">
      <WebhookSettings csrf={csrf} timezone={data.profile.timezone} />
    </Section>
    <Section id="api-tokens" title="API tokens" meta="Read your own data from your own scripts.">
      <ApiTokenSettings csrf={csrf} timezone={data.profile.timezone} />
    </Section>
    <Section id="activity" title="Account log" meta="Keys, computers, project merges, apps and reviews: what happened to your account. Only you see it.">
      <ActivityLog timezone={data.profile.timezone} />
    </Section>
    <DataExportSettings />
    <Section id="history" title="Delete history" meta="Remove some days, or one project, for good." danger>
      <DeleteHistory csrf={csrf} projects={data.projects.map(project => project.id)} refresh={refresh} />
    </Section>
    <DangerSettings data={data} csrf={csrf} />
    </div>
  </div>;
}

function SettingsNavigation() {
  const [active, setActive] = useState<SettingsSectionId>("profile");
  const groups = settingsGroups;
  // The type argument keeps every group's ids: left to infer, TypeScript takes the first group's.
  const items = groups.flatMap<(typeof settingsGroups)[number]["items"][number]>(group => group.items);

  useEffect(() => {
    const targets = items.map(([id]) => document.getElementById(id)).filter((target): target is HTMLElement => Boolean(target));
    if (!targets.length) return;
    let frame = 0;
    const update = () => {
      if (frame) return;
      frame = window.requestAnimationFrame(() => {
        frame = 0;
        const atBottom = window.scrollY > 0 && window.innerHeight + window.scrollY >= document.documentElement.scrollHeight - 8;
        const marker = (window.innerWidth <= 901 ? 124 : 96) + 16;
        const current = atBottom ? targets[targets.length - 1] :
          [...targets].reverse().find(target => target.getBoundingClientRect().top <= marker);
        setActive((current ?? targets[0]).id as SettingsSectionId);
      });
    };
    update();
    window.addEventListener("scroll", update, { passive: true });
    window.addEventListener("resize", update);
    return () => {
      window.cancelAnimationFrame(frame);
      window.removeEventListener("scroll", update);
      window.removeEventListener("resize", update);
    };
  }, []);

  function jumpToSection(id: SettingsSectionId) {
    const section = document.getElementById(id);
    if (!section) return;
    setActive(id);
    if (window.location.hash !== `#${id}`) {
      const url = new URL(window.location.href);
      url.hash = id;
      window.history.pushState(null, "", url);
    }
    const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    section.scrollIntoView({ block: "start", behavior: reduceMotion ? "auto" : "smooth" });
  }

  function moveTab(event: KeyboardEvent<HTMLButtonElement>, index: number) {
    const nextIndex = event.key === "ArrowRight" ? (index + 1) % items.length :
      event.key === "ArrowLeft" ? (index - 1 + items.length) % items.length :
      event.key === "Home" ? 0 : event.key === "End" ? items.length - 1 : -1;
    if (nextIndex < 0) return;
    event.preventDefault();
    const next = items[nextIndex];
    document.getElementById(`settings-tab-${next[0]}`)?.focus();
    jumpToSection(next[0]);
  }

  return <>
    <aside className="settings-sidebar" aria-label="Settings navigation">
      <nav className="settings-links" aria-label="Settings sections">
        {groups.map(group => <div key={group.label} className="settings-nav-group">
          <h2 className="settings-nav-group-title">{group.label}</h2>
          <div className="settings-nav-items">
            {group.items.map(([id, label]) => <a key={id} className="settings-nav-link" href={`#${id}`}
              aria-current={active === id ? "location" : undefined}>{label}</a>)}
          </div>
        </div>)}
      </nav>
    </aside>
    <div className="settings-mobile-nav" role="tablist" aria-label="Settings sections">
      {items.map(([id, label], index) => <button key={id} id={`settings-tab-${id}`} type="button" role="tab"
        aria-controls={id} aria-selected={active === id} aria-current={active === id ? "location" : undefined}
        tabIndex={active === id ? 0 : -1} className="settings-mobile-tab" onClick={() => jumpToSection(id)}
        onKeyDown={event => moveTab(event, index)}>{label}</button>)}
    </div>
  </>;
}


type ComparisonRule = "v8" | "v9" | "v10" | "v11" | "parallax_1";
type TrackingComparison = {
  date: string;
  timezone: string;
  rule: ComparisonRule;
  counted_s: number | null;
  current_s: number | null;
  reading_review_s: number;
};

const trackingRules: Record<ComparisonRule, string> = {
  parallax_1: "parallax_1 · Current rule",
  v11: "V11 · Older rule",
  v10: "V10 · Observed input",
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
  const [rule, setRule] = useState<ComparisonRule>("parallax_1");
  const [result, setResult] = useState<TrackingComparison | null>(null);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const request = useRef<AbortController | null>(null);

  useEffect(() => () => {
    request.current?.abort();
    request.current = null;
  }, []);

  async function compare(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (request.current) return;
    if (isDemo()) return setError("Sample data. There is no day to compare.");
    const controller = new AbortController();
    request.current = controller;
    setPending(true);
    setResult(null);
    setError("");
    try {
      const query = new URLSearchParams({ date, rule });
      const result = await withRequestTimeout(async (signal) => {
        const response = await fetch(`/api/app/settings/tracking-comparison?${query}`, {
          credentials: "same-origin", cache: "no-store", headers: { Accept: "application/json" }, signal,
        });
        const data = await response.json().catch(() => null);
        if (!response.ok || !data) {
          throw new Error(typeof data?.error === "string" ? data.error : "Couldn't compare right now. Try again.");
        }
        return data as TrackingComparison;
      }, 12_000, "Couldn't compare right now. Try again.", controller.signal);
      setResult(result);
    } catch (problem) {
      if (!controller.signal.aborted) setError(problem instanceof Error ? problem.message : "Couldn't compare right now. Try again.");
    } finally {
      if (request.current === controller) {
        request.current = null;
        setPending(false);
      }
    }
  }

  return <Section id="tracking" title="Time tracking" meta="Choose whether supported clients note quiet Markdown reading and compare counting rules for a past day.">
    <SettingsForm action="/settings/markdown-reading" csrf={csrf} refresh={refresh} className={plain + " mb-4"}>
      {pending => <>
        <SwitchField key={String(data.markdown_reading)} name="enabled" value="1" defaultChecked={data.markdown_reading === true} disabled={pending}
          label="Note quiet Markdown reading"
          description="Off by default. Supported computers can note when a Markdown document an agent edited is in the foreground. The current rule does not count it; it can appear as reading to review. Turning this on can take about five minutes to reach your computers. Turning this off stops new notes after the preference syncs but keeps old activity." />
        <div className={buttonRow}><Submit pending={pending}>Save reading preference</Submit></div>
      </>}
    </SettingsForm>
    <form onSubmit={compare} className="settings-form-stack" aria-busy={pending}>
      <p className={caption}>Replay one day of synced activity with a different counting rule. This preview does not change your saved totals, public stats, or submitted hours.</p>
      <Field label={`Day (${timezone})`} id="tracking-comparison-day">
        <input id="tracking-comparison-day" className={control} type="date" required value={date}
          min="1970-01-01" max={today} disabled={pending}
          onChange={e => { setDate(e.target.value); setResult(null); setError(""); }} />
      </Field>
      <Field label="Counting rule" description="Compare current or historical estimates for this day." id="tracking-comparison-rule">
        <select id="tracking-comparison-rule" className={control} value={rule} disabled={pending}
          onChange={e => { setRule(e.target.value as ComparisonRule); setResult(null); setError(""); }}>
          <option value="parallax_1">{trackingRules.parallax_1}</option>
          <option value="v11">{trackingRules.v11}</option>
          <option value="v10">{trackingRules.v10}</option>
          <option value="v9">{trackingRules.v9}</option>
          <option value="v8">{trackingRules.v8}</option>
        </select>
      </Field>
      <div className={buttonRow}>
        <Button type="submit" disabled={pending || !date}>{pending ? "Comparing…" : "Compare day"}</Button>
        <a className="underline underline-offset-4" href="/docs/counting-rule/">How time is counted</a>
      </div>
      {error && <p role="alert" className={caption}>{error}</p>}
      <div role="status" aria-atomic="true">
        {result && <><dl className="grid gap-2 sm:grid-cols-2">
          <div><dt className={caption}>{trackingRules[result.rule]}</dt><dd className="ui-label">{comparisonDuration(result.counted_s)}</dd></div>
          {result.rule !== "parallax_1" && <div><dt className={caption}>{trackingRules.parallax_1}</dt><dd className="ui-label">{comparisonDuration(result.current_s)}</dd></div>}
        </dl>
          {result.reading_review_s > 0 && <p className={caption + " mt-2"}><strong>Reading or thinking to review (temporary pilot):</strong> {comparisonDuration(result.reading_review_s)} fell outside the automatic estimate on at least one device. This is an evidence flag, not a fraud finding or a penalty.</p>}
        </>}
        {!result && !error && !pending && <p className={caption}>Choose a day and rule to preview a comparison.</p>}
      </div>
    </form>
    <div className="settings-note">
      <h3 className="ui-label">Optional browser context</h3>
      <p className={caption}>Open the Parallax extension in each browser and turn on <strong>Include documentation-tab context</strong> if you want it. It is off by default. It shares a documentation label and, if you allow access to the listed sites, how many words are on screen with a scrambled code for which part; never URLs, titles, or page content.</p>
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
  return <Section id="profile" title="Profile" meta="Manage the name, handle, time zone, and public profile others see.">
    <SettingsForm action="/settings/profile" csrf={csrf} refresh={refresh} className={plain}>
      {pending => <div key={formKey} className={plain}>
        <div className="settings-row-group">
          <Field label="Username" description="This handle appears in your public Parallax profile." id="settings-username">
            <input id="settings-username" className={control} name="username" defaultValue={p.username} required minLength={2} maxLength={32} pattern={"[a-z0-9][a-z0-9_\\-]{1,31}"} autoComplete="off" />
          </Field>
          <Field label="Display name" description="Use a name people recognize across Parallax." id="settings-display-name">
            <input id="settings-display-name" className={control} name="display_name" defaultValue={p.display_name} maxLength={64} />
          </Field>
          <Field label="Time zone" description="Sets the day boundary for your activity and reports." id="settings-timezone">
            <select id="settings-timezone" className={control} name="timezone" defaultValue={detected ?? p.timezone}>
              {timezones.map(tz => <option key={tz}>{tz}</option>)}
            </select>
            {detected && <span className={caption}>Your browser reports {detected}; save to use it.</span>}
          </Field>
        </div>
        <div className="settings-row-group settings-row-group-separated" aria-label="Public profile preferences">
          <h3 className="settings-group-title">Public profile</h3>
          <SwitchField name="is_public" defaultChecked={p.is_public} label={<>Make <code>/@{p.username}</code> public</>}
            description="Let people visit your profile page." />
          <SwitchField name="show_ai_tools" defaultChecked={p.show_ai_tools} label="Show AI tools on my profile"
            description="Display the tools connected to your tracked work." />
          <SwitchField name="hide_projects" defaultChecked={p.hide_projects} label="Keep every project hidden"
            description="Hides each project you have, and new ones. Your own totals stay. Show single ones again under Projects." />
        </div>
        <div className={buttonRow}><Submit pending={pending}>Save profile</Submit></div>
      </div>}
    </SettingsForm>
    <p className={caption + " mt-4"}>{verification(p)}{p.email && ` · ${p.email}`}{p.slack_id && ` · Slack ${p.slack_id}`}</p>
  </Section>;
}

function ProjectSettings({ data: { projects, merge_targets }, csrf, refresh }: Actions & { data: SettingsData }) {
  const [search, setSearch] = useState("");
  const query = search.trim().toLocaleLowerCase();
  const visibleProjects = projects.filter(project => [project.id, project.repo_url ?? "", ...project.merged]
    .join(" ").toLocaleLowerCase().includes(query));
  return <Section id="projects" title="Projects" meta="Hide project names from public pages or combine aliases for work that belongs together.">
    {projects.length ? <div className="settings-form-stack">
      <Field label="Search projects" description="Search project names, repository links, and merged aliases." id="settings-project-search">
        <input id="settings-project-search" className={control} type="search" value={search} onChange={event => setSearch(event.target.value)}
          placeholder="Find a project" autoComplete="off" />
      </Field>
      <p className={caption} role="status" aria-live="polite">
        {visibleProjects.length === projects.length ? `${projects.length} projects` : `${visibleProjects.length} of ${projects.length} projects`}
      </p>
      {visibleProjects.length ? <ul className="settings-list">
        {visibleProjects.map(p => <li key={p.id} className={settingRow}>
          <div className="settings-item">
            <div className="min-w-0">
              <p className="ui-label break-words">{p.id}</p>
              <div className="settings-project-details"><RepositoryLink name={p.id} href={p.repo_url} /><span className={caption}>{p.hidden ? "Hidden on your profile" : "Visible on your profile"}</span></div>
            </div>
            <div className="settings-project-actions">
              {merge_targets.length > 1 && <SettingsForm action="/settings/projects/merge" csrf={csrf} refresh={refresh} className="settings-inline-form">
                {pending => <>
                  <input type="hidden" name="from" value={p.id} />
                  <select className="ui-control settings-merge" name="into" required defaultValue="" aria-label={`Merge ${p.id} into`}>
                    <option value="" disabled>Merge into…</option>
                    {merge_targets.filter(t => t !== p.id).map(t => <option key={t}>{t}</option>)}
                  </select>
                  <Button size="sm" type="submit" aria-label={`Merge ${p.id}`} disabled={pending}>{pending ? "Saving…" : "Merge"}</Button>
                </>}
              </SettingsForm>}
              <SettingsForm action="/settings/projects" csrf={csrf} refresh={refresh} className="settings-inline-form">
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
          {p.merged.length > 0 && <ul className="settings-project-aliases">
            {p.merged.map(alias => <li key={alias} className="settings-item">
              <span className={caption + " break-words"}>{alias} merged into {p.id}</span>
              <SettingsForm action="/settings/projects/unmerge" csrf={csrf} refresh={refresh} className="settings-inline-form">
                {pending => <><input type="hidden" name="alias" value={alias} /><Button size="sm" type="submit" disabled={pending} aria-label={`Unmerge ${alias}`}>{pending ? "Saving…" : "Unmerge"}</Button></>}
              </SettingsForm>
            </li>)}
          </ul>}
        </li>)}
      </ul> : <EmptyState title="No projects match" text="Try a different name, repository link, or alias." />}
    </div> : <EmptyState title="No projects yet" text="Projects appear here once a computer reports activity." />}
  </Section>;
}

function TokenSettings({ data: { tokens, token_data }, csrf, refresh }: Actions & { data: SettingsData }) {
  const [enabled, setEnabled] = useState(tokens.on);
  useEffect(() => setEnabled(tokens.on), [tokens.on]);
  return <Section id="tokens" title="Token stats" meta="Choose whether Parallax collects token usage and whether to show it publicly.">
    <div className="settings-form-stack">
      <SettingsForm action="/settings/tokens" csrf={csrf} refresh={refresh} className="settings-form-stack">
        {pending => <>
          <input type="hidden" name="on" value={enabled ? "1" : "0"} />
          <SwitchField checked={enabled} onChange={event => setEnabled(event.currentTarget.checked)} disabled={pending}
            label="Collect token stats" description="Store token counts reported by your connected AI tools." />
          {enabled && <SwitchField key={String(tokens.public)} name="public" defaultChecked={tokens.public} disabled={pending}
            label="Show token stats publicly" description="Display token usage on your public profile and project pages." />}
          {!enabled && token_data && <p className={caption}>Saved token stats remain in your private data until you delete them.</p>}
          <div className={buttonRow}><Submit pending={pending}>Save token settings</Submit></div>
        </>}
      </SettingsForm>
      {tokens.on ? <SettingsForm action="/settings/tokens" csrf={csrf} refresh={refresh} className="settings-form-stack settings-divider settings-subsection"
        confirm={form => form.has("delete") ? "Turn off token stats and permanently delete the token data Parallax already has?" : undefined}>
        {pending => <>
          <input type="hidden" name="on" value="0" />
          <SwitchField name="delete" disabled={pending} label="Also delete saved token stats"
            description="This permanently removes token data Parallax already has." />
          <div className={buttonRow}><Submit pending={pending} quiet>Turn off token stats</Submit></div>
        </>}
      </SettingsForm> : token_data && <SettingsForm action="/settings/tokens" csrf={csrf} refresh={refresh} className="settings-divider settings-subsection"
        confirm="Permanently delete the token data Parallax already has?">
        {pending => <><input type="hidden" name="on" value="0" /><input type="hidden" name="delete" value="1" /><Submit pending={pending} quiet>Delete saved token stats</Submit></>}
      </SettingsForm>}
    </div>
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
  return <Section id="editor" title="Editor key" meta="Connect WakaTime-compatible editor plugins to Parallax’s language tracking endpoint.">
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
        {key ? <div className="settings-key-summary">
          <div className="settings-key-copy">
            <p className="settings-row-label">Current key</p>
            <p className={caption}>Masked for security · created {key.created} · last used {key.last_used}</p>
          </div>
          <code className="settings-key-mask" aria-label={`Editor key ${key.prefix} followed by hidden characters`}>{key.prefix}<span aria-hidden="true">••••••••••••</span></code>
        </div> : <EmptyState title="No editor key yet" text="Create one to connect a WakaTime-compatible plugin." />}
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
  return <Section id="devices" title="Computers" meta="Rename connected computers or unlink one to stop future uploads while keeping its history.">
    {devices.length ? <ul className="settings-list">
      {devices.map(d => <li key={d.id} className={settingRow}>
        <div className="settings-item">
          <div className="min-w-0">
            <p className="ui-label break-words">{d.name}</p>
            <p className={caption}>{d.os}{d.version && ` · v${d.version}`}</p>
            <DevicePresence lastSeen={d.last_seen} revoked={d.revoked} />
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

function DevicePresence({ lastSeen, revoked }: { lastSeen: string; revoked: boolean }) {
  const ago = lastSeen.replace(/^seen\s*/i, "");
  const recent = /^(?:just now|[1-4] mins? ago)$/i.test(ago);
  const text = revoked ? `Unlinked · ${ago === "not seen yet" ? "not seen yet" : `last seen ${ago}`}` :
    ago === "not seen yet" ? "Not seen yet" : `Last seen ${ago}`;
  return <p className="settings-device-presence">
    <span className={`settings-presence-dot${recent && !revoked ? " is-recent" : ""}`} aria-hidden="true" />
    <span>{text}</span>
  </p>;
}

function SessionSettings({ csrf }: { csrf: string }) {
  return <Section id="sessions" title="Sessions" meta="Sign out of this browser session when you are finished.">
    <div className="settings-row">
      <div className="settings-row-copy">
        <span className="settings-row-label">This browser</span>
        <p className={caption}>End the session you are using now.</p>
      </div>
      <div className="settings-row-control">
        <form method="post" action="/auth/logout">
          <input type="hidden" name="csrf" value={csrf} />
          <Button type="submit" variant="quiet">Sign out here</Button>
        </form>
      </div>
    </div>
  </Section>;
}

function DataExportSettings() {
  return <Section id="data" title="Your data" meta="Download a portable export of your profile and tracking history.">
    <div className="settings-row">
      <div className="settings-row-copy">
        <span className="settings-row-label">Account export</span>
        <p className={caption}>Includes your profile, computers, projects, tracked time, editor heartbeats, token stats, and events.</p>
      </div>
      <div className="settings-row-control">
        <a className={buttonClass("quiet")} href="/settings/export" download>Download my data</a>
      </div>
    </div>
  </Section>;
}

function DangerSettings({ data: { self_delete, profile }, csrf }: { data: SettingsData; csrf: string }) {
  const [confirm, setConfirm] = useState("");
  return <Section id="danger" title="Danger zone" meta="End every signed-in session or permanently delete your Parallax account." danger>
    <div className="settings-form-stack">
      <div className="settings-row">
        <div className="settings-row-copy">
          <span className="settings-row-label">Sign out everywhere</span>
          <p className={caption}>End all active browser sessions for your account.</p>
        </div>
        <div className="settings-row-control">
          <form method="post" action="/auth/logout-all">
            <input type="hidden" name="csrf" value={csrf} />
            <Button type="submit" variant="quiet">Sign out everywhere</Button>
          </form>
        </div>
      </div>
      {self_delete && <form className="settings-delete-form" method="post" action="/settings/delete" onSubmit={event => {
        if (confirm.trim() !== profile.username) event.preventDefault();
      }}>
        <input type="hidden" name="csrf" value={csrf} />
        <Field label={`Type ${profile.username} to confirm`} description="This permanently removes your account, computers, events, and tracked time." id="settings-delete-confirm">
          <input id="settings-delete-confirm" className={control} name="confirm" value={confirm}
            onChange={event => setConfirm(event.target.value)} required autoComplete="off" />
        </Field>
        <div className="settings-row-actions">
          <Button type="submit" className="settings-delete-button" disabled={confirm.trim() !== profile.username}>Delete my account</Button>
        </div>
      </form>}
    </div>
  </Section>;
}

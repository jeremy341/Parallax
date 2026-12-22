/**
 * Data for the Prompts, Computers and Settings pages.
 *
 * The shapes mirror what the website reads from the server (`site/src/app/api.ts`, `types.ts`, `settings-api.tsx`):
 *   GET /api/app/prompts?from=&to=&project=   -> Prompts
 *   GET /api/app/dashboard                    -> Dashboard.devices -> Computer[]
 *   GET /api/app/settings                     -> SettingsSummary (profile part only)
 *
 * How the app authenticates to `/api/app/*` is an OPEN decision (CONTRACT.md, report section 7). Until it is made the
 * default source is `sampleExtraSource`, and every page shows a visible "Sample data" marker while it is in use.
 * `httpExtraSource` is a typed stub that throws. Nothing here signs in, stores a token or invents an endpoint.
 */

// ---------------------------------------------------------------------------------------------------------------
// Types (same field names as the server's JSON)
// ---------------------------------------------------------------------------------------------------------------

/** GET /api/app/prompts. The server sends counts and word counts only, never prompt text. */
export interface Prompts {
  generated_at: number; // unix seconds
  from: string; // YYYY-MM-DD
  to: string; // YYYY-MM-DD
  project: string | null;
  /** false: the server sent no prompt counts for this range. Never show zeros then. */
  reported: boolean;
  total_prompts: number | null;
  /** null: no word counts were reported */
  avg_words: number | null;
  per_tool: { id: string; name: string; prompts: number }[];
  /** zero-filled, oldest first */
  per_day: { date: string; prompts: number }[];
}

/** One linked computer, as the dashboard's `devices` list reports it. */
export interface Computer {
  id: number;
  name: string;
  /** as the tracker sends it, e.g. "windows" */
  os: string;
  /** "" when unknown */
  version: string;
  /** true when below the server's configured agent minimum */
  needs_update?: boolean;
  /** null when the server has no minimum */
  min_version?: string | null;
  /** seen in the last 10 minutes */
  online: boolean;
  /** null: never seen */
  last_seen_s_ago: number | null;
  events: number;
  /** null: not reported; "none": the device cannot see windows */
  focus_backend: string | null;
  idle_backend: string | null;
}

/** The part of GET /api/app/settings the desktop Settings page reads. Email and Slack are left out on purpose. */
export interface SettingsSummary {
  profile: {
    username: string;
    display_name: string;
    is_public: boolean;
    show_ai_tools: boolean;
    hide_projects: boolean;
    timezone: string;
    /** "verified" | "pending" | "needs_submission" | "ineligible" | null, as the server sends it */
    verification_status: string | null;
  };
  markdown_reading: boolean;
  tokens: { on: boolean; public: boolean };
}

export interface PromptsQuery {
  /** Number of days ending today, both ends inclusive. */
  days: number;
  project: string | null;
}

export type ExtraSourceKind = 'sample' | 'http';

export interface ExtraSource {
  readonly kind: ExtraSourceKind;
  prompts(query: PromptsQuery): Promise<Prompts>;
  computers(): Promise<Computer[]>;
  settings(): Promise<SettingsSummary>;
}

// ---------------------------------------------------------------------------------------------------------------
// Helpers the pages share
// ---------------------------------------------------------------------------------------------------------------

/** A computer that cannot report both the active window and idle/input signals. Same rule as the website. */
export const isBlind = (d: Pick<Computer, 'focus_backend' | 'idle_backend'>): boolean =>
  !d.focus_backend || d.focus_backend === 'none' || !d.idle_backend || d.idle_backend === 'none';

const OS_NAMES: Record<string, string> = { windows: 'Windows', macos: 'macOS', linux: 'Linux' };
export const osName = (os: string): string => OS_NAMES[os] ?? (os || 'Unknown system');

/** "2026-11-26" -> "Nov 26". Parsed as a calendar date so the viewer's time zone cannot shift it. */
export function shortDate(iso: string): string {
  const [y, m, d] = iso.split('-').map(Number);
  return new Date(y, m - 1, d).toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
}

export function ago(secondsAgo: number | null): string {
  if (secondsAgo === null) return 'never';
  if (secondsAgo < 90) return 'just now';
  if (secondsAgo < 3600) return `${Math.floor(secondsAgo / 60)} min ago`;
  if (secondsAgo < 86400) return `${Math.floor(secondsAgo / 3600)} h ago`;
  return `${Math.floor(secondsAgo / 86400)} d ago`;
}

// ---------------------------------------------------------------------------------------------------------------
// Sample source
// ---------------------------------------------------------------------------------------------------------------

/**
 * Page states can be forced in the browser with `?sample=empty|error|slow|unreported` so each one can be looked at
 * without a server. This only applies to the sample source, which is labelled "Sample data" everywhere it is shown.
 */
export type SampleScenario = 'ok' | 'empty' | 'error' | 'slow' | 'unreported';

export function sampleScenario(): SampleScenario {
  if (typeof location === 'undefined') return 'ok';
  const value = new URLSearchParams(location.search).get('sample');
  return value === 'empty' || value === 'error' || value === 'slow' || value === 'unreported' ? value : 'ok';
}

const wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

async function sampleGate(): Promise<SampleScenario> {
  const scenario = sampleScenario();
  await wait(scenario === 'slow' ? 4000 : 220);
  if (scenario === 'error') throw new Error('Sample failure: the server did not answer. This is a test state, not a real error.');
  return scenario;
}

const pad = (n: number) => String(n).padStart(2, '0');
const isoDate = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;

/** Fixed 30-day series, oldest first. Invented, and only ever shown as sample data. */
const SAMPLE_DAILY = [
  9, 14, 0, 0, 21, 17, 26, 12, 8, 0, 0, 19, 24, 31, 15, 22, 0, 0, 18, 27, 23, 11, 29, 14, 0, 0, 16, 25, 20, 13,
];
const SAMPLE_TOOLS = [
  { id: 'claude-code', name: 'Claude Code', share: 0.5 },
  { id: 'codex', name: 'Codex', share: 0.32 },
  { id: 'cursor', name: 'Cursor', share: 0.18 },
];

/** Split `total` by `shares` so the parts add up to exactly `total`. */
function apportion(total: number, shares: number[]): number[] {
  const raw = shares.map((s) => s * total);
  const parts = raw.map(Math.floor);
  let left = total - parts.reduce((a, b) => a + b, 0);
  const order = raw.map((r, i) => [r - Math.floor(r), i] as const).sort((a, b) => b[0] - a[0]);
  for (const [, i] of order) {
    if (left <= 0) break;
    parts[i] += 1;
    left -= 1;
  }
  return parts;
}

function samplePrompts({ days, project }: PromptsQuery, scenario: SampleScenario): Prompts {
  const span = Math.min(Math.max(Math.round(days), 1), SAMPLE_DAILY.length);
  const end = new Date();
  const dates = Array.from({ length: span }, (_, i) => {
    const d = new Date(end.getFullYear(), end.getMonth(), end.getDate() - (span - 1 - i));
    return isoDate(d);
  });
  const base = { generated_at: Math.floor(Date.now() / 1000), from: dates[0], to: dates[span - 1], project };
  if (scenario === 'unreported') {
    return { ...base, reported: false, total_prompts: null, avg_words: null, per_tool: [], per_day: dates.map((date) => ({ date, prompts: 0 })) };
  }
  const series = scenario === 'empty' ? dates.map(() => 0) : SAMPLE_DAILY.slice(SAMPLE_DAILY.length - span);
  const total = series.reduce((a, b) => a + b, 0);
  const tools = apportion(total, SAMPLE_TOOLS.map((t) => t.share));
  return {
    ...base,
    reported: true,
    total_prompts: total,
    avg_words: total === 0 ? null : 38.4,
    per_tool: SAMPLE_TOOLS.map((t, i) => ({ id: t.id, name: t.name, prompts: tools[i] })).filter((t) => t.prompts > 0),
    per_day: dates.map((date, i) => ({ date, prompts: series[i] })),
  };
}

function sampleComputers(scenario: SampleScenario): Computer[] {
  if (scenario === 'empty') return [];
  return [
    {
      id: 1,
      name: 'Studio desktop',
      os: 'windows',
      version: '0.1.21',
      online: true,
      last_seen_s_ago: 42,
      events: 18432,
      focus_backend: 'win32',
      idle_backend: 'win32',
    },
    {
      id: 2,
      name: 'Laptop',
      os: 'macos',
      version: '0.1.19',
      needs_update: true,
      min_version: '0.1.20',
      online: false,
      last_seen_s_ago: 3 * 3600,
      events: 6120,
      focus_backend: 'appkit',
      idle_backend: 'iokit',
    },
    {
      id: 3,
      name: 'Linux box',
      os: 'linux',
      version: '0.1.21',
      online: false,
      last_seen_s_ago: 4 * 86400,
      events: 902,
      focus_backend: 'none',
      idle_backend: 'none',
    },
    {
      id: 4,
      name: 'Spare laptop',
      os: 'linux',
      version: '',
      online: false,
      last_seen_s_ago: null,
      events: 0,
      focus_backend: null,
      idle_backend: null,
    },
  ];
}

function sampleSettings(): SettingsSummary {
  return {
    profile: {
      username: 'sample-user',
      display_name: 'Sample User',
      is_public: true,
      show_ai_tools: true,
      hide_projects: false,
      timezone: 'Europe/Paris',
      verification_status: 'verified',
    },
    markdown_reading: false,
    tokens: { on: true, public: false },
  };
}

export const sampleExtraSource: ExtraSource = {
  kind: 'sample',
  async prompts(query) {
    return samplePrompts(query, await sampleGate());
  },
  async computers() {
    return sampleComputers(await sampleGate());
  },
  async settings() {
    await sampleGate();
    return sampleSettings();
  },
};

// ---------------------------------------------------------------------------------------------------------------
// Real source (not connected)
// ---------------------------------------------------------------------------------------------------------------

const NOT_CONNECTED =
  'The app is not connected to the server yet. How the app signs in to read your dashboard data has not been decided.';

/** Typed stub for the real HTTP source. It makes no request. */
export const httpExtraSource: ExtraSource = {
  kind: 'http',
  async prompts() {
    throw new Error(NOT_CONNECTED);
  },
  async computers() {
    throw new Error(NOT_CONNECTED);
  },
  async settings() {
    throw new Error(NOT_CONNECTED);
  },
};

/** The pages talk to this. Switch to `httpExtraSource` once the sign-in decision is made. */
export const extraSource: ExtraSource = sampleExtraSource;

/** Where the website's pages live, for "do this on the website" links. https only; the Rust side allow-lists it. */
export const WEBSITE = 'https://parallax.dino.icu';

// ---------------------------------------------------------------------------------------------------------------
// H5: management actions (Computers: rename, unlink, revoke. Projects: archive, repository)
//
// Nothing here reaches the server yet. The sample manager keeps its changes in memory for this session only, and the
// pages say so ("Sample data: nothing was changed on the server."). While the app is not connected, every change
// rejects with NOT_CONNECTED_YET, so no page can pretend that a change was saved.
// ---------------------------------------------------------------------------------------------------------------

export const SAMPLE_NOTICE = 'Sample data: nothing was changed on the server.';
export const NOT_CONNECTED_YET = 'Not connected yet. The app cannot reach your Parallax account, so nothing was changed.';

export const COMPUTER_NAME_MAX = 64;
export const REPOSITORY_URL_MAX = 2048;

/** How a linked computer stands on the server. "unlinked" and "revoked" are final in the app. */
export type ComputerLink = 'linked' | 'unlinked' | 'revoked';

export interface ManagedComputer extends Computer {
  link: ComputerLink;
}

/** The settings the app can change for one project. `name` is the project id. */
export interface ProjectSettings {
  name: string;
  archived: boolean;
  /** https only, no credentials, no query or fragment. null: no link. */
  repo_url: string | null;
  /** true: the link is the server's suggestion, not one you set. */
  repo_suggested: boolean;
}

export type Checked<T> = { ok: true; value: T } | { ok: false; message: string };

/** A computer name: trimmed, 1 to 64 characters, plain text on one line. */
export function checkComputerName(raw: string): Checked<string> {
  const name = raw.trim();
  if (!name) return { ok: false, message: 'Enter a name for this computer.' };
  if (name.length > COMPUTER_NAME_MAX) return { ok: false, message: `Use ${COMPUTER_NAME_MAX} characters or fewer.` };
  if (/[\u0000-\u001f\u007f]/.test(name)) return { ok: false, message: 'Use plain text on one line.' };
  return { ok: true, value: name };
}

/** A repository link: trimmed, https only, no username or password, no query or fragment, 2048 characters at most. */
export function checkRepositoryUrl(raw: string): Checked<string> {
  const value = raw.trim();
  if (!value) return { ok: false, message: 'Enter an https:// address, or use Remove link to clear it.' };
  if (value.length > REPOSITORY_URL_MAX) return { ok: false, message: `Use ${REPOSITORY_URL_MAX.toLocaleString('en-US')} characters or fewer.` };
  if (/[\s\u0000-\u001f\u007f]/.test(value)) return { ok: false, message: 'The address cannot contain spaces or line breaks.' };
  if (value.includes('?') || value.includes('#')) return { ok: false, message: 'Remove the ? query or # fragment from the address.' };
  let url: URL;
  try {
    url = new URL(value);
  } catch {
    return { ok: false, message: 'Enter a full address, starting with https://.' };
  }
  if (url.protocol !== 'https:' || !url.hostname) return { ok: false, message: 'Use an https:// address.' };
  if (url.username || url.password) return { ok: false, message: 'Remove the username or password from the address.' };
  return { ok: true, value: url.href };
}

export interface ManageSource {
  /** The linked computers, with their state on the server. Rejects with the reason when the list cannot be read. */
  computers(): Promise<ManagedComputer[]>;
  /** Rejects with a user-readable message when the name is invalid or the change fails. */
  renameComputer(id: number, name: string): Promise<ManagedComputer>;
  unlinkComputer(id: number): Promise<ManagedComputer>;
  revokeComputer(id: number): Promise<ManagedComputer>;
  projectSettings(): Promise<ProjectSettings[]>;
  setArchived(name: string, archived: boolean): Promise<ProjectSettings>;
  setRepository(name: string, url: string | null): Promise<ProjectSettings>;
}

type ComputerOverlay = { name?: string; link?: ComputerLink };

/** Sample changes only. Lost when the app restarts, by design. */
const sampleComputerChanges = new Map<number, ComputerOverlay>();

const SAMPLE_PROJECTS: ProjectSettings[] = [
  { name: 'tracker-daemon', archived: false, repo_url: 'https://git.example.com/sample/tracker-daemon', repo_suggested: false },
  { name: 'web-dashboard', archived: false, repo_url: null, repo_suggested: false },
  { name: 'desktop-shell', archived: false, repo_url: 'https://git.example.com/sample/desktop-shell', repo_suggested: true },
  { name: 'data-notebooks', archived: false, repo_url: null, repo_suggested: false },
  { name: 'cli-tools', archived: false, repo_url: null, repo_suggested: false },
  { name: 'dotfiles', archived: true, repo_url: null, repo_suggested: false },
  { name: 'notes-site', archived: false, repo_url: null, repo_suggested: false }
];
const sampleProjectChanges = new Map<string, ProjectSettings>(SAMPLE_PROJECTS.map((p) => [p.name, p]));

const requireSample = (): void => {
  if (extraSource.kind !== 'sample') throw new Error(NOT_CONNECTED_YET);
};

const applyComputerChanges = (c: Computer): ManagedComputer => {
  const change = sampleComputerChanges.get(c.id);
  return { ...c, name: change?.name ?? c.name, link: change?.link ?? 'linked' };
};

async function baseComputer(id: number): Promise<Computer> {
  const found = (await extraSource.computers()).find((c) => c.id === id);
  if (!found) throw new Error('This computer is no longer in your list. Refresh the page to see the current list.');
  return found;
}

const projectCopy = (s: ProjectSettings): ProjectSettings => ({ ...s });

function projectNow(name: string): ProjectSettings {
  if (!name) throw new Error('Projects without a name cannot be changed.');
  return projectCopy(sampleProjectChanges.get(name) ?? { name, archived: false, repo_url: null, repo_suggested: false });
}

export const manageSource: ManageSource = {
  async computers() {
    return (await extraSource.computers()).map(applyComputerChanges);
  },
  async renameComputer(id, name) {
    requireSample();
    const checked = checkComputerName(name);
    if (!checked.ok) throw new Error(checked.message);
    const found = await baseComputer(id);
    if (applyComputerChanges(found).link !== 'linked') throw new Error('An unlinked or revoked computer cannot be renamed.');
    sampleComputerChanges.set(id, { ...sampleComputerChanges.get(id), name: checked.value });
    return applyComputerChanges(found);
  },
  async unlinkComputer(id) {
    requireSample();
    return setSampleLink(id, 'unlinked');
  },
  async revokeComputer(id) {
    requireSample();
    return setSampleLink(id, 'revoked');
  },
  async projectSettings() {
    requireSample();
    await wait(150);
    return [...sampleProjectChanges.values()].map(projectCopy);
  },
  async setArchived(name, archived) {
    requireSample();
    projectNow(name);
    await wait(220);
    const next = { ...projectNow(name), archived };
    sampleProjectChanges.set(name, next);
    return projectCopy(next);
  },
  async setRepository(name, url) {
    requireSample();
    projectNow(name);
    let value: string | null = null;
    if (url !== null) {
      const checked = checkRepositoryUrl(url);
      if (!checked.ok) throw new Error(checked.message);
      value = checked.value;
    }
    await wait(220);
    const next: ProjectSettings = { ...projectNow(name), repo_url: value, repo_suggested: false };
    sampleProjectChanges.set(name, next);
    return projectCopy(next);
  }
};

async function setSampleLink(id: number, link: 'unlinked' | 'revoked'): Promise<ManagedComputer> {
  const found = await baseComputer(id);
  if (applyComputerChanges(found).link !== 'linked') throw new Error('This computer is already unlinked or revoked.');
  sampleComputerChanges.set(id, { ...sampleComputerChanges.get(id), link });
  return applyComputerChanges(found);
}

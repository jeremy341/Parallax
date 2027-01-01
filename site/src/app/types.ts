// The JSON contract between the Rust server (crates/server/src/api/app.rs) and the pages under /app/.
// Every route is same-origin and uses the browser session cookie. All durations are seconds.
// "Counted" time is what the counting rule of its day counted (parallax_1 now). Agent runtime is separate and never added to it.

export type ClassId = "interaction" | "docs" | "typing" | "reading" | "editing" | "testing" | "terminal" | "bridge" | "trip" | "other";

export interface User {
  username: string;
  display_name: string | null;
  avatar: string | null; // SVG markup, not a URL
  role: "user" | "reviewer" | "admin";
  timezone: string; // IANA name, e.g. "Europe/Berlin"
  is_public: boolean;
}

/** GET /api/app/me. 401 {"error": string} when signed out. */
export interface Me {
  user: User;
  csrf: string; // send back on any future POST
  programs?: boolean; // leads at least one program
}

export interface DayTotal {
  date: string; // YYYY-MM-DD in the user's timezone
  counted_s: number;
  agent_s: number;
  together_s?: number; // counted while an agent turn ran. Not sent by the server: undefined means "not reported"
}

export interface ClassTotal {
  id: ClassId;
  seconds: number;
}

export interface NamedTotal {
  name: string;
  seconds: number;
}

/** A stretch of today's counted time, in hours since local midnight. */
export interface TodaySpan {
  start_h: number;
  end_h: number;
  class: ClassId;
  project?: string; // not sent by the server yet
}

/** A stretch of today, in elapsed hours since the account’s day started. */
export interface Period {
  start_h: number;
  end_h: number;
}

/** A project seen twice. `agent_s` is undefined when it is not reported, which is not the same as zero. */
export interface ProjectTotal extends NamedTotal {
  linkable?: boolean; // whether a project detail exists, when known
  repo_url?: string | null; // HTTPS repository metadata, never synthesized in the UI
  repo_suggested?: boolean; // false when the owner set the private destination
  agent_s?: number;
}

/** A missing field means "not reported", never "none". */
export interface TodayDetail {
  day_start_ts?: number; // unix seconds at the start of the account's local day
  day_end_ts?: number; // unix seconds at the start of the next local day; DST days need not be 24h
  timezone?: string; // IANA timezone for clock labels
  you?: Period[]; // when there was keyboard or mouse input
  agent?: Period[]; // when an agent turn was running
  projects?: ProjectTotal[]; // today only; `seconds` is counted time
}

export interface Device {
  id: number;
  name: string;
  os: string; // as the tracker sends it, e.g. "windows"
  version: string; // "" when unknown
  needs_update?: boolean; // true when below the server's configured agent minimum
  min_version?: string | null; // null when the server has no minimum
  online: boolean; // seen in the last 10 minutes
  last_seen_s_ago: number | null; // null: never seen
  events: number;
  focus_backend: string | null; // null: not reported; "none": the device cannot see windows
  idle_backend: string | null;
}

/** One slice of recorded time: a day and an hour, with what it was spent on. Agent runtime is its own field. */
export interface Entry {
  date: string; // YYYY-MM-DD in the user's timezone
  hour: number; // 0 to 23
  project: string; // "" means no project
  language: string; // "" means no editor plugin reported one
  editor: string; // "" means not reported
  os: string; // as the tracker sends it, e.g. "windows"
  kind: ClassId;
  counted_s: number;
  agent_s: number;
  /** The part of counted_s that passed while an agent turn ran: at most both counted_s and agent_s.
      Not sent by the server. undefined means "not reported", never zero. */
  together_s?: number;
}

/** GET /api/app/dashboard */
export interface Dashboard {
  history?: Entry[]; // up to 365 local days; optional for older servers
  generated_at: number; // unix seconds
  today: DayTotal;
  week: { counted_s: number; agent_s: number }; // the last 7 days including today
  all_time_counted_s: number;
  streak_days: number;
  days: DayTotal[]; // exactly 30 entries, oldest first, today last; days with nothing are zeros
  projects: ProjectTotal[]; // last 30 days, counted, largest first; name "" means no project
  today_detail?: TodayDetail; // optional for older servers
  classes: ClassTotal[]; // last 30 days, counted, largest first
  languages: NamedTotal[]; // last 30 days, largest first; empty when no editor plugin reported any
  today_spans: TodaySpan[]; // sorted by start_h
  devices: Device[]; // not revoked
}

export interface Commit {
  short: string; // short hash
  url: string | null;
  at: number; // unix seconds
  files: number;
  added: number;
  removed: number;
}

/** GET /api/app/project?name=<project id, URL encoded>. 404 {"error": string} when there is none. */
export interface Project {
  name: string;
  color?: string;
  description?: string;
  tags?: string[];
  repo_suggested?: boolean;
  repo_url: string | null; // https only
  hidden: boolean;
  archived?: boolean;
  first_seen: number; // unix seconds
  last_seen: number;
  total_counted_s: number;
  week_counted_s: number;
  week_agent_s: number;
  commit_count: number;
  days: DayTotal[]; // exactly 30 entries, oldest first, today last
  classes: ClassTotal[]; // last 30 days
  languages: NamedTotal[]; // last 30 days
  commits: Commit[]; // newest first, at most 15
}

export type WindowKindId = "video" | "social" | "game" | "chat" | "debugging" | "code_review" | "deploying" | "planning" | "design" | "meeting" | "mail";

/** GET /api/app/windows?from=&to=&project=. Seconds of counted time by what the window in front was for. */
/** One week beside the one before (GET /api/app/week). */
export interface Week {
  from: string;
  to: string;
  today: string;
  timezone: string;
  running: boolean;
  /** The first day with counted time on the account. */
  first_day: string | null;
  /** Days of the week that have begun, and of the week before that they are compared with. */
  compared_days: number;
  days: { date: string; counted_s: number; kinds: { kind: string; seconds: number }[] }[];
  total: WeekSum;
  previous: WeekSum | null;
  streak: number;
  /** Daily and weekly goals. `off_days`: days off among those compared, which `reached_days` leaves out. */
  goals: { id: number; period: "day" | "week"; project: string | null; languages: string[]; days_off: number[]; off_days: number; target_s: number; made: string | null; done_s: number; reached_days: number }[];
  later_goals: number;
}
export interface WeekSum {
  counted_s: number;
  days_worked: number;
  best: { date: string; counted_s: number } | null;
  top: { project: string; counted_s: number } | null;
}

export interface WindowDays {
  from: string;
  to: string;
  ever: boolean; // whether any computer has ever reported a window kind
  counted_s: number;
  known_s: number; // counted time with a window of any kind in front; the rest is not known
  hint: { id: WindowKindId; seconds: number }[]; // video, social, game, chat
  labels: { id: WindowKindId; seconds: number }[]; // the finer kinds of work
}

/** GET /api/app/prompts?from=&to=&project=. Prompt counts are not sent for every device; `reported` says whether any were. */
export interface Prompts {
  generated_at: number; // unix seconds
  from: string; // YYYY-MM-DD
  to: string; // YYYY-MM-DD
  project: string | null;
  reported: boolean; // false: the server sent no prompt counts for this range. Never show zeros then.
  total_prompts: number | null;
  avg_words: number | null; // null: no word counts were reported
  per_tool: { id: string; name: string; prompts: number }[];
  per_day: { date: string; prompts: number }[]; // zero-filled, oldest first
}

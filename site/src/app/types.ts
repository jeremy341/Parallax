// The JSON contract between the Rust server (crates/server/src/api/app.rs) and the pages under /app/.
// Every route is same-origin and uses the browser session cookie. All durations are seconds.
// "Counted" time is what the current rule (credit_v8) counted. Agent runtime is separate and never added to it.

export type ClassId = "typing" | "reading" | "editing" | "testing" | "terminal" | "bridge" | "trip" | "other";

/** Four exclusive portions of observed time. Untracked wall time is outside this total. */
export interface Buckets {
  human_only_s: number;
  human_agent_s: number;
  agent_only_s: number;
  unknown_s: number;
  observed_s: number;
}

export interface RecordedRange {
  start_date: string;
  end_date: string;
  timezone: string;
  project?: string | null;
  device_id?: number | null;
  available_from?: number;
}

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
}

export interface DayTotal {
  date: string; // YYYY-MM-DD in the user's timezone
  counted_s: number;
  agent_s: number;
  buckets?: Buckets;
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

/** A stretch of today, in hours since local midnight. */
export interface Period {
  start_h: number;
  end_h: number;
}

/** A project seen twice. `agent_s` is undefined when it is not reported, which is not the same as zero. */
export interface ProjectTotal extends NamedTotal {
  agent_s?: number;
}

/** The other side of today. Not sent by the server yet: a missing field means "not reported", never "none". */
export interface TodayDetail {
  you?: Period[] | null; // null when the backend cannot report input presence
  agent?: Period[]; // when an agent turn was running
  projects?: ProjectTotal[]; // today only; `seconds` is counted time
}

export interface Device {
  id: number;
  name: string;
  os: string; // as the tracker sends it, e.g. "windows"
  version: string; // "" when unknown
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
  buckets?: Buckets;
  /** The part of counted_s that passed while an agent turn ran: at most both counted_s and agent_s.
      Not sent by the server. undefined means "not reported", never zero. */
  together_s?: number;
}

/** GET /api/app/dashboard */
export interface Dashboard {
  project_labels?: Record<string, string>;
  buckets?: Buckets;
  range?: RecordedRange;
  credit_rule?: string;
  accounting_revision?: string;
  coverage_policy?: string;
  history?: Entry[]; // up to a year. Not sent by the server yet: missing means "not reported"
  generated_at: number; // unix seconds
  today: DayTotal;
  week: { counted_s: number; agent_s: number }; // the last 7 days including today
  all_time_counted_s: number;
  streak_days: number;
  days: DayTotal[]; // exactly 30 entries, oldest first, today last; days with nothing are zeros
  projects: ProjectTotal[]; // last 30 days, counted, largest first; name "" means no project
  today_detail?: TodayDetail; // not sent by the server yet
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
  display_name?: string | null;
  buckets?: Buckets;
  range?: RecordedRange;
  name: string;
  repo_url: string | null; // https only
  hidden: boolean;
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

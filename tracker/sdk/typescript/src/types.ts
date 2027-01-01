/** Field names are the server's own. */

// crates/server/src/api/read.rs (trust_json). `yellow` only in `me`, to a verified program with a client secret.
export interface TrustFactor {
  trust_level: "blue" | "green" | "red" | "yellow";
  trust_value: number;
}

// crates/server/src/api/read.rs (CATEGORIES)
export type Category = "ai coding" | "coding" | "running tests" | "researching";

// crates/server/src/api/read.rs (entry)
export interface StatEntry {
  name: string;
  total_seconds: number;
  text: string;
  hours: number;
  minutes: number;
  percent: number;
  digital: string;
}

export interface LanguageEntry extends StatEntry {
  color: string;
}

// crates/server/src/api/read.rs (stats)
export interface Stats {
  username: string;
  /** A string here, a number elsewhere. */
  user_id: string;
  is_coding_activity_visible: boolean;
  is_other_usage_visible: boolean;
  status: string;
  start: string;
  end: string;
  range: string;
  human_readable_range: string;
  total_seconds: number;
  daily_average: number;
  human_readable_total: string;
  human_readable_daily_average: string;
  /** With `features` holding `languages`, which is the default. */
  languages?: LanguageEntry[];
  /** With `features` holding `projects`. */
  projects?: StatEntry[];
  /** With `filter_by_project` and `features` holding `projects`. */
  unique_total_seconds?: number;
  streak: number;
  parallax: {
    /** Seconds by kind of work; a kind with none is absent. */
    focus_seconds: Record<string, number>;
    categories: Record<Category, number>;
    agent_seconds: number;
  };
}

export interface StatsResponse {
  data: Stats;
  trust_factor: TrustFactor;
}

// crates/server/src/api/read.rs (project_rows)
export interface ProjectDetail {
  name: string;
  total_seconds: number;
  languages: string[];
  repo_url: string | null;
  total_heartbeats: number;
  first_heartbeat: string;
  last_heartbeat: string;
  most_recent_heartbeat: string;
  archived: boolean;
}

// crates/server/src/api/read.rs (heartbeat_spans): times are Unix seconds
export interface Span {
  start_time: number;
  end_time: number;
  duration: number;
}

// crates/server/src/api/read.rs (my_profile)
export interface Me {
  id: number;
  username: string;
  display_name: string | null;
  emails: string[];
  slack_id: string | null;
  github_username: null;
  trust_factor: TrustFactor;
}

// crates/server/src/api/read.rs (my_hours)
export interface Hours {
  start_date: string;
  end_date: string;
  total_seconds: number;
}

// crates/server/src/api/read.rs (my_projects)
export type MyProject = Pick<ProjectDetail, "name" | "total_seconds" | "most_recent_heartbeat" | "languages" | "archived">;

// crates/server/src/api/project_time.rs
export interface ProjectTime {
  user_id: number;
  banned: boolean;
  start_time: string;
  end_time: string;
  total_seconds: number;
  ai_seconds: number;
  /** Always 0: Parallax has no lapses. */
  lapse_seconds: number;
  /** One for each name asked. A hidden or unknown one has 0. */
  projects: Array<{ name: string; total_seconds: number; ai_seconds: number; lapse_seconds: number; lapse_clips: never[] }>;
}

// crates/server/src/api/connect.rs (token_info)
export interface TokenInfo {
  resource_owner_id: number;
  scope: Scope[];
  expires_in: number;
  application: { uid: string };
  created_at: number;
}

// crates/server/src/api/read.rs (board), leaderboard.rs (Entry)
export interface Leaderboard {
  period: "daily" | "last_7_days";
  start_date: string;
  date_range: string;
  generated_at: string;
  entries: Array<{
    rank: number;
    user: { id: number; username: string; handle: string; avatar_url: string | null };
    total_seconds: number;
  }>;
}

// crates/server/src/connections.rs (SCOPES). `review` is for verified programs only: a Parallax admin marks a program
// verified. An unverified program's link asking for it shows an error page (403), not an approval.
export type Scope = "profile" | "read" | "review";

// crates/server/src/api/connect.rs (token). There is no refresh token.
export interface TokenResponse {
  access_token: string;
  token_type: "Bearer";
  /** Seconds, 16 years as Hackatime says. A connection unused for 90 days ends long before. */
  expires_in: number;
  /** Space separated. */
  scope: string;
  created_at: number;
}

// The rest is crates/server/src/submissions/data.rs.

export interface ProgramKey {
  kind: "program_key";
  prefix: string;
  /** `verified` is what a Parallax admin set. Without it every other program route answers `not_verified`. */
  program: { slug: string; name: string; verified: boolean };
  /** Empty while the program is not verified. */
  reads: string[];
  only: string;
  rate_limit: { per_second: number; burst: number };
}

// crates/server/src/submissions/api.rs: `code` on a `ParallaxApiError` from the program API.
export type ProgramErrorCode =
  | "unauthorized" | "not_allowed" | "not_verified" | "not_found" | "invalid" | "conflict" | "rate_limited" | "internal";

/** Exactly one of them. */
export type PeopleLookup = { id: number } | { email: string } | { slack_id: string } | { username: string };

export interface Person {
  id: number;
  username: string;
  timezone: string;
  scopes: Scope[];
  /**
   * Whether their record can be read: time, timeline, checks, pictures, window totals and claims. False without `review`,
   * and for a connection approved before `review` covered the whole record, until they approve your program again.
   */
  record_open: boolean;
}

export interface PersonTime {
  user_id: number;
  start: string;
  end: string;
  timezone: string;
  projects: Array<{ name: string; total_seconds: number }>;
  total_seconds: number;
  /** Every computer has sent well past the end of the dates. A late upload can still change the figure. */
  final: boolean;
}

export interface TimelineStretch {
  start_ms: number;
  end_ms: number;
  project: string;
  kind: string;
  rule: string;
  /** A number standing for one computer, the same across reads. */
  computer: number;
  agent_secs: number;
  /** Seconds of the stretch with input seen on any of their computers. `null` when none reports input. */
  input_secs: number | null;
  uploaded_late_secs: number;
  late_without_receipt_secs: number;
}

export interface Written {
  counted_secs: number;
  uploaded_late_secs: number;
  late_without_receipt_secs: number;
  receipts_in_use: boolean;
}

export interface PersonTimeline {
  user_id: number;
  username: string;
  name: string | null;
  timezone: string;
  joined_ms: number;
  computers: number;
  start: string;
  end: string;
  projects: string[];
  total_seconds: number;
  final: boolean;
  stretches: TimelineStretch[];
  written: Written;
  environment: { virtual_machines: string[]; remote_sessions: string[] };
}

export interface PersonWindows {
  user_id: number;
  start: string;
  end: string;
  /** The projects answered for. */
  projects: string[];
  total_seconds: number;
  /** Counted time with a window of any known kind in front. The rest is not known, never "focused". */
  known_seconds: number;
  /** Totals for all that was asked. A hint, not a judgement: a video can be a tutorial, a chat can be about the work. */
  seconds: { video: number; social: number; game: number; chat: number };
}

export interface PersonChecks {
  user_id: number;
  start: string;
  end: string;
  projects: string[];
  /** For information. Nothing here adds, removes or blocks time. */
  checks: Array<{
    id: string;
    level: string;
    title: string;
    explanation: string;
    honest: string;
    evidence: Array<{ text: string; day: string | null; start_ms: number | null; end_ms: number | null }>;
    more: number;
  }>;
  clear: Array<{ id: string; title: string }>;
}

export interface PersonPictures {
  user_id: number;
  start: string;
  end: string;
  pictures: Array<{ request: number; at_ms: number; type: "picture"; content_type: string; bytes: number; why: string }>;
}

export interface PictureBytes {
  content_type: string;
  bytes: Uint8Array;
}

export interface NewClaim {
  /** Account id or username. */
  user: string | number;
  projects: string[];
  start: string;
  end: string;
  /** Your own id, 1 to 200 characters, one claim for each person. */
  external_ref: string;
  hours_claimed?: number;
}

export interface Claim {
  id: number;
  external_ref: string;
  user_id: number;
  projects: string[];
  start: string;
  end: string;
  /** The signed text. Keep it with `hash`, `key_id` and `signature`. */
  claim: string;
  hash: string;
  key_id: string | null;
  signature: string | null;
  counted_secs: number;
  counted_now_secs: number;
  final: boolean;
  still_matches: boolean;
  /** Ids of your own claims for this person that cover some of the same minutes. */
  overlaps: number[];
}

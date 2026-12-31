/** Field names are the server's own. */

// crates/server/src/api/read.rs (trust_json)
export interface TrustFactor {
  trust_level: "blue" | "green" | "red";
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

// crates/server/src/submissions/api.rs (list_body)
export type SubmissionStatus = "waiting" | "approved" | "rejected" | "changes" | "withdrawn";

// crates/server/src/submissions/mod.rs (reason_text)
export type ReasonCode =
  | "banned"
  | "time_not_shown"
  | "already_counted"
  | "other_work"
  | "not_own_work"
  | "outside_rules"
  | "demo_missing"
  | "repo_unreadable"
  | "readme_missing"
  | "unfinished"
  | "wrong_dates"
  | "other"
  | (string & {});

// crates/server/src/submissions/mod.rs (Decision::view), checks.rs (Check::cited)
export interface Decision {
  at_ms: number;
  outcome: "approved" | "rejected" | "changes";
  approved_secs: number | null;
  reasons: Array<{ code: ReasonCode; text: string }>;
  message: string;
  cuts: Array<{ start_ms: number; end_ms: number; reason: ReasonCode; text: string }>;
  /** The checks the reviewer relied on. Their evidence is not sent to programs. */
  checks: Array<{ id: string; title: string; explanation: string; honest: string }>;
}

// crates/server/src/submissions/mod.rs (appeal_of)
export interface Appeal {
  at_ms: number;
  text: string;
  answered_ms: number | null;
}

// crates/server/src/submissions/api.rs (out)
export interface Submission {
  id: number;
  external_id: string;
  participant: { id: number; username: string };
  title: string;
  repo_url: string;
  demo_url: string;
  projects: string[];
  from: string;
  to: string;
  status: SubmissionStatus;
  round: number;
  claimed_secs: number;
  counted_secs: number;
  approved_secs: number | null;
  submitted_ms: number;
  updated_ms: number;
  decision: Decision | null;
  appeal: Appeal | null;
  appeal_until_ms: number | null;
  review_url: string;
}

// crates/server/src/submissions/api.rs (struct In)
export interface NewSubmission {
  /** Your own id, 1 to 100 characters. */
  external_id: string;
  /** Account id, username or Slack ID. */
  participant: string | number;
  title: string;
  description: string;
  repo_url: string;
  demo_url: string;
  /** 1 to 20 project names. */
  projects: string[];
  /** `YYYY-MM-DD` in the participant's time zone; at most 92 days. */
  from: string;
  to: string;
  /** Left out: everything that is free. */
  claimed_secs?: number;
}

// crates/server/src/connections.rs (SCOPES)
export type Scope = "profile" | "read" | "review";

// crates/server/src/api/connect.rs (token). There is no expiry and no refresh token.
export interface TokenResponse {
  access_token: string;
  token_type: "Bearer";
  /** Space separated. */
  scope: string;
  created_at: number;
}

// The JSON of the program endpoints, as written in tracker/docs/review.md. Times are `_ms` since 1970, lengths `_secs`.

export type Role = "lead" | "reviewer";
export type Status = "waiting" | "second_look" | "approved" | "rejected" | "changes" | "withdrawn";
export type Outcome = "approved" | "changes" | "rejected";
export type Level = "notice" | "info";
export type ProofStatus = "open" | "sent" | "ok" | "not_ok" | "missed" | "not_reviewed";
export type Show = "waiting" | "second_look" | "appeal" | "mine" | "done";

export interface Program { slug: string; name: string; role: Role; verified: boolean; waiting: number }

/** GET /api/programs */
export interface Home {
  user: { username: string; name: string | null };
  csrf: string;
  programs: Program[];
  can_create: boolean;
}

export interface Invite { program: { slug: string; name: string }; role: Role; expires_ms: number; member: boolean }

export interface Claim { by: string; mine: boolean; until_ms: number }

export interface QueueRow {
  id: number;
  external_id: string;
  title: string;
  username: string;
  name: string | null;
  status: Status;
  claimed_secs: number;
  counted_secs: number;
  approved_secs: number | null;
  submitted_ms: number;
  updated_ms: number;
  round: number;
  notices: number;
  infos: number;
  claim: Claim | null;
  appeal: boolean;
  /** false: the participant removed the program, and the evidence is closed. */
  connected: boolean;
}

export interface Queue {
  counts: { waiting: number; second_look: number; appeal: number; mine: number };
  oldest_ms: number | null;
  rows: QueueRow[];
}

export interface Cut { start_ms: number; end_ms: number; reason: string; text?: string }
export interface Reason { code: string; text: string }

export interface Evidence { text: string; day: string | null; start_ms: number | null; end_ms: number | null }
export interface Check {
  id: string;
  level: Level;
  title: string;
  explanation: string;
  honest: string;
  evidence: Evidence[];
  more: number;
}

export interface Decision {
  at_ms: number;
  outcome: Outcome;
  approved_secs: number | null;
  reasons: Reason[];
  message: string;
  cuts: Cut[];
  checks: Check[];
  /** Reviewers only. */
  by?: string;
}

export interface Held extends Decision { by: string; note: string }

export interface KindSecs { kind: string; secs: number }

export interface Commit {
  sha: string;
  at_ms: number;
  project: string;
  files: number;
  added: number;
  removed: number;
  url: string | null;
  github: "match" | "differ" | "missing" | null;
}

export interface Repo {
  url: string;
  error: string | null;
  fork_of: string | null;
  created_ms: number | null;
  readme: boolean | null;
  matched: number;
  differ: number;
  missing: number;
  unseen: number;
}

export interface ProofRequest {
  id: number;
  why: string;
  start_ms: number;
  end_ms: number;
  status: ProofStatus;
  note: string | null;
  /** Time shown by the pictures: neighbours at most 15 seconds apart. */
  covered_secs: number;
  pictures: number[];
}

export interface Other {
  id: number;
  title: string;
  status: Status;
  submitted_ms: number;
  approved_secs: number | null;
  same_repo: boolean;
  username: string;
}

export interface Reply { name: string; text: string }

export interface Workspace extends Omit<QueueRow, "appeal"> {
  program: { slug: string; name: string };
  description: string;
  repo_url: string;
  demo_url: string;
  projects: string[];
  from: string;
  to: string;
  start_ms: number;
  end_ms: number;
  version: number;
  /** The last three are null once the program is removed. */
  person: { username: string; name: string | null; timezone: string | null; joined_ms: number | null; computers: number | null };
  counted_now_secs: number;
  agent_secs: number;
  input_secs: number;
  kinds: KindSecs[];
  days: { day: string; secs: number; kinds: KindSecs[] }[];
  stretches: { start_ms: number; end_ms: number; kind: string; project: string }[];
  stretches_more: number;
  commits: Commit[];
  commits_more: number;
  github: { state: "waiting" | "done" | "off" | "failed"; repos: Repo[] };
  checks: Check[];
  clear: { id: string; title: string }[];
  checked_ms: number | null;
  proof: { on: boolean; requests: ProofRequest[] };
  others: Other[];
  notes: { at_ms: number; by: string; text: string }[];
  history: { at_ms: number; by: string; text: string; detail: string | null }[];
  decision: Decision | null;
  held: Held | null;
  appeal: { at_ms: number; text: string } | null;
  /** The final decision of the round before this one. */
  earlier?: (Decision & { round: number }) | null;
  /** This round was sent back after a second look and waits again. */
  sent_back?: { at_ms: number; by: string; note: string } | null;
  /** The program has second look on. */
  second_look: boolean;
  replies: Reply[];
  can: { claim: boolean; decide: boolean; second: boolean; reopen: boolean };
}

export interface Settings {
  slug: string;
  name: string;
  about: string;
  verified: boolean;
  second_look: boolean;
  second_look_hours: number;
  second_look_one_in: number;
  appeal_days: number;
  checks: { id: string; title: string; explanation: string; level: Level; on: boolean }[];
  replies: Reply[];
}

export interface Team {
  members: { username: string; name: string | null; role: Role; since_ms: number; you: boolean }[];
  invites: { id: number; role: Role; by: string; expires_ms: number }[];
  reviewed: { username: string; decided: number; last_ms: number }[];
}

export interface Developers {
  client_id: string;
  has_secret: boolean;
  addresses: string[];
  connected: number;
  keys: { prefix: string; name: string; created_ms: number; last_used_ms: number | null }[];
  webhooks: { id: number; url: string; created_ms: number; off_reason: string | null; last_status: number | null; last_attempt_ms: number | null }[];
  deliveries: {
    id: number; webhook_id: number; event: string; submission_id: number | null;
    state: "pending" | "sent" | "failed" | "dropped"; attempts: number; last_status: number | null; last_error: string | null; created_ms: number;
  }[];
}

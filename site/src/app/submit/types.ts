// The JSON of the submission and review endpoints, as written in tracker/docs/review.md.
// Times are `_ms` since 1970, lengths are `_secs`.

export type Status = "waiting" | "second_look" | "approved" | "rejected" | "changes" | "withdrawn";
export type Outcome = "approved" | "changes" | "rejected";
export type Level = "notice" | "info";
export type ProofStatus = "open" | "sent" | "ok" | "not_ok" | "missed" | "not_reviewed";

export interface Program { slug: string; name: string; about: string }

export interface Row {
  id: number;
  program: { slug: string; name: string };
  title: string;
  status: Status;
  claimed_secs: number;
  approved_secs: number | null;
  submitted_ms: number;
  updated_ms: number;
}

export interface SubmissionsHome {
  enabled: boolean;
  programs: Program[];
  projects: { id: string; last_ms: number; repo_url: string | null }[];
  submissions: Row[];
}

export interface Preview {
  counted_secs: number;
  used_secs: number;
  available_secs: number;
  days: { day: string; secs: number }[];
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
}

export interface Mine extends Row {
  description: string;
  repo_url: string;
  demo_url: string;
  projects: string[];
  from: string;
  to: string;
  counted_secs: number;
  round: number;
  decision: Decision | null;
  appeal: { at_ms: number; text: string; answered_ms: number | null } | null;
  can: { edit: boolean; withdraw: boolean; appeal: boolean };
  appeal_until_ms: number | null;
  timeline: { at_ms: number; by: "you" | "reviewer" | "server"; text: string }[];
}

export interface Claim { by: string; mine: boolean; until_ms: number }

export interface QueueRow extends Row {
  username: string;
  name: string | null;
  round: number;
  notices: number;
  infos: number;
  claim: Claim | null;
  appeal: boolean;
}

export type Show = "waiting" | "second_look" | "appeal" | "mine" | "done";

export interface Queue {
  programs: { slug: string; name: string }[];
  counts: { waiting: number; second_look: number; appeal: number; mine: number };
  oldest_ms: number | null;
  rows: QueueRow[];
}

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

export interface Held {
  by: string;
  at_ms: number;
  outcome: Outcome;
  approved_secs: number | null;
  reasons: Reason[];
  message: string;
  cuts: Cut[];
  checks: Check[];
  note: string;
}

export interface Workspace extends Row {
  description: string;
  repo_url: string;
  demo_url: string;
  projects: string[];
  from: string;
  to: string;
  start_ms: number;
  end_ms: number;
  round: number;
  version: number;
  person: {
    username: string;
    name: string | null;
    /** null for those who are not told it */
    trust: string | null;
    timezone: string;
    joined_ms: number;
    computers: number;
    site_reviewer_link: boolean;
  };
  claim: Claim | null;
  counted_secs: number;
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
  others: { id: number; program: { slug: string; name: string } | string; title: string; status: Status; submitted_ms: number; approved_secs: number | null; same_repo: boolean; username: string }[];
  notes: { at_ms: number; by: string; text: string }[];
  history: { at_ms: number; by: string; text: string; detail: string | null }[];
  decision: Decision | null;
  held: Held | null;
  appeal: { at_ms: number; text: string } | null;
  second_look: boolean;
  can: { claim: boolean; decide: boolean; second: boolean; reopen: boolean };
}

/** GET /api/app/review/programs. The document names the endpoint but not its shape; see the report. */
export interface ReviewProgram {
  slug: string;
  name: string;
  about: string;
  open: boolean;
  second_look: boolean;
  reviewers: (string | { username: string })[];
}

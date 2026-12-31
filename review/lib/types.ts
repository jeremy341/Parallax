// Every shape in tracker/docs/review.md and review-desk.md. `_ms` is since 1970, `_secs` a length.

export type Role = "lead" | "reviewer" | "fraud";
export type Marker = "final" | "no_review";
export type Status = "waiting" | "second_look" | "ban_proposed" | "approved" | "rejected" | "changes" | "withdrawn";
export type Outcome = "approved" | "changes" | "rejected" | "ban";
export type Show = "waiting" | "second_look" | "appeal" | "mine" | "done" | "ban_proposed" | "fraud";
export type Sort = "oldest" | "newest" | "hours";
export type Flag = "notice" | "fraud" | "held";

export interface Person { username: string; name: string | null }

export interface Home {
  user: Person;
  csrf: string;
  programs: { slug: string; name: string; role: Role; verified: boolean; waiting: number }[];
  can_create: boolean;
}

export interface Invitation {
  program: { slug: string; name: string };
  role: Role;
  expires_ms: number;
  member: boolean;
}

export interface You extends Person {
  role: Role;
  markers: Marker[];
  can: { review: boolean; final: boolean; fraud: boolean; lead: boolean };
}

/** Counts of lists you may not open are null. */
export interface Counts {
  waiting: number | null;
  second_look: number | null;
  ban_proposed: number | null;
  fraud: number | null;
  appeal: number | null;
  mine: number | null;
}

export interface Desk {
  slug: string;
  name: string;
  verified: boolean;
  you: You;
  csrf: string;
  programs: { slug: string; name: string }[];
  counts: Counts;
  guidelines: { version: number; read: number };
  second_look: boolean;
  members: number;
  /** Added by the desk from the team list: display names, and who else could answer what you decide. */
  names?: Record<string, string>;
  cover?: { confirm: boolean; ban: boolean };
}

export interface Claim { by: string | null; mine: boolean; until_ms: number }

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
  connected: boolean;
  held: boolean;
  fraud: "asked" | "scored" | null;
  banned: boolean;
  first_by: string | null;
  /** The newest first-pass or final decision of this round. */
  decided: { by: string | null; outcome: Outcome; approved_secs: number | null; at_ms: number } | null;
  /** An open ban proposal, for leads and the person who made it. */
  ban: { by: string | null; message: string; note: string; days: number | null; at_ms: number } | null;
  /** An open fraud review request, for those who may see scores and the one who asked. */
  fraud_ask: { by: string | null; note: string } | null;
  /** The newest score and its note, for those who may see scores. */
  fraud_score: number | null;
  fraud_note: string | null;
  appealed_ms: number | null;
}

export interface QueueQuery {
  show?: Show;
  q?: string;
  sort?: Sort;
  flag?: Flag;
  from?: string;
  to?: string;
  page?: number;
  size?: number;
}

/** A list and what narrows it, without its page. */
export type ListQuery = Omit<QueueQuery, "page" | "size">;

export interface Queue {
  counts: Partial<Counts>;
  oldest_ms: number | null;
  total: number;
  page: number;
  size: number;
  rows: QueueRow[];
}

export interface Check {
  id: string;
  level: "notice" | "info";
  title: string;
  explanation: string;
  honest: string;
  evidence: { text: string; day: string | null; start_ms: number | null; end_ms: number | null }[];
  more: number;
}

export interface Cut { start_ms: number; end_ms: number; reason: string; text?: string }
export interface Answer { id: string; label: string; value: string | number | boolean }

export interface Decision {
  at_ms: number;
  outcome: Outcome;
  approved_secs: number | null;
  reasons: { code: string; text: string }[];
  cuts: Cut[];
  checks: { id: string; title: string; explanation: string; honest: string }[];
  message: string;
  note?: string;
  by?: string | null;
  answers?: Answer[];
}

export interface Field {
  id: string;
  label: string;
  help: string;
  kind: "checkbox" | "text" | "number" | "select";
  options: string[];
  required: boolean;
  archived: boolean;
}

export interface Reply { name: string; text: string }

/** What only a list row has. The workspace says these in its own shapes. */
type RowOnly = "appeal" | "held" | "fraud" | "decided" | "ban" | "fraud_ask" | "fraud_score" | "fraud_note" | "appealed_ms";

export interface Workspace extends Omit<QueueRow, RowOnly> {
  program: { slug: string; name: string };
  description: string;
  repo_url: string | null;
  demo_url: string | null;
  projects: string[];
  from: string;
  to: string;
  start_ms: number;
  end_ms: number;
  version: number;
  person: { username: string; name: string | null; timezone: string | null; joined_ms: number | null; computers: number | null };
  counted_now_secs: number;
  /** What upload receipts say about when the record was written. Null while the program may not look. */
  written?: { counted_secs: number; uploaded_late_secs: number; late_without_receipt_secs: number; receipts_in_use: boolean } | null;
  /** The claim frozen when it was sent, beside the record as it is now. */
  frozen?: { round: number; hash: string; signed: boolean; made_ms: number; counted_secs: number; still_counted_secs: number; differs: boolean } | null;
  /** Virtual machines and remote sessions the computers behind this time reported. Context only. */
  environment?: { virtual_machines: string[]; remote_sessions: string[] } | null;
  agent_secs: number;
  input_secs: number;
  kinds: { kind: string; secs: number }[];
  days: { day: string; secs: number; kinds: { kind: string; secs: number }[] }[];
  stretches: { start_ms: number; end_ms: number; kind: string; project: string }[];
  stretches_more: number;
  commits: { sha: string; at_ms: number; project: string; files: number; added: number; removed: number; url: string | null; github: "match" | "differ" | "missing" | null }[];
  commits_more: number;
  github: {
    state: "waiting" | "done" | "off" | "failed";
    repos: { url: string; error: string | null; fork_of: string | null; created_ms: number | null; readme: boolean | null; matched: number; differ: number; missing: number; unseen: number }[];
  };
  checks: Check[];
  clear: { id: string; title: string }[];
  checked_ms: number | null;
  proof: { on: boolean; requests: { id: number; why: string; start_ms: number; end_ms: number; status: string; note: string | null; covered_secs: number; pictures: number[] }[] };
  others: { id: number; title: string; status: Status; submitted_ms: number; approved_secs: number | null; same_repo: boolean; username: string }[];
  notes: { at_ms: number; by: string; text: string }[];
  history: { at_ms: number; by: string; text: string; detail: string | null }[];
  decision: Decision | null;
  held: Decision | null;
  appeal: { at_ms: number; text: string } | null;
  earlier: (Decision & { round: number }) | null;
  sent_back: { at_ms: number; by: string | null; note: string | null } | null;
  second_look: boolean;
  replies: Reply[];
  my_replies: Reply[];
  hold: { by: string | null; at_ms: number; reason: string; mine: boolean } | null;
  fraud: {
    asked: { by: string | null; at_ms: number; note: string } | null;
    scores: { score: number; note: string; by: string | null; at_ms: number; round: number }[];
  } | null;
  ban: { message: string; note: string; days: number | null; by: string | null; at_ms: number } | null;
  fields: Field[];
  first_answers: Answer[];
  around: { prev: number | null; next: number | null; at: number; total: number } | null;
  can: {
    claim: boolean; decide: boolean; second: boolean; reopen: boolean;
    hold: boolean; unhold: boolean; fraud_ask: boolean; fraud_score: boolean; ban_propose: boolean; ban_decide: boolean; ban_drop: boolean;
  };
}

export interface Opened { repo: boolean; demo: boolean; secs: number }

export interface DecisionForm {
  outcome: Outcome;
  days?: number | null;
  approved_secs?: number;
  cuts: Cut[];
  reasons: string[];
  checks: string[];
  message: string;
  note: string;
  version: number;
  answers?: Record<string, string | number | boolean>;
  opened?: Opened;
}

export interface LogRow {
  id: number;
  submission_id: number;
  title: string;
  username: string;
  reviewer: string;
  outcome: Outcome;
  kind: string;
  state: string;
  round: number;
  claimed_secs: number;
  approved_secs: number | null;
  message: string;
  note: string;
  opened: Opened | null;
  at_ms: number;
}

export interface Paged<T> { total: number; page: number; size: number; rows: T[] }
export interface Log extends Paged<LogRow> { reviewers: Person[] }

export interface Stats {
  days: number;
  totals: { approved: number; changes: number; rejected: number; waiting: number; approved_secs: number; claimed_secs: number; median_wait_secs: number | null; oldest_ms: number | null };
  by_day: { day: string; approved: number; changes: number; rejected: number }[];
  reviewers: (Person & { approved: number; changes: number; rejected: number; confirmed: number; sent_back: number; median_secs: number | null; last_ms: number | null })[];
}

export interface AuditRow { at_ms: number; by: string | null; text: string; detail: string | null }

export interface Ban {
  id: number;
  username: string;
  message: string;
  note: string;
  proposed_by: string | null;
  confirmed_by: string | null;
  at_ms: number;
  until_ms: number | null;
  lifted: { at_ms: number; by: string | null; reason: string } | null;
  submission_id: number | null;
}

export interface Guidelines { text: string; version: number; read: number }

export interface Team {
  members: (Person & { role: Role; markers: Marker[]; since_ms: number; you: boolean; decided: number; last_ms: number | null })[];
  invites: { id: number; role: Role; by: string | null; expires_ms: number }[];
  reviewed: { username: string; decided: number; last_ms: number }[];
}

export interface SettingsForm {
  name: string;
  about: string;
  second_look: boolean;
  second_look_hours: number;
  second_look_one_in: number;
  appeal_days: number;
  checks_off: string[];
  replies: Reply[];
}

export interface Settings extends Omit<SettingsForm, "checks_off"> {
  slug: string;
  verified: boolean;
  checks: { id: string; title: string; explanation: string; level: "notice" | "info"; on: boolean }[];
  /** Archived ones too. */
  fields: Field[];
}

export interface Developers {
  client_id: string;
  has_secret: boolean;
  addresses: string[];
  connected: number;
  /** Where the submit link sends people on to; empty while it is off. */
  form_url: string;
  submit_url: string;
  keys: { prefix: string; name: string; created_ms: number; last_used_ms: number | null }[];
  webhooks: { id: number; url: string; created_ms: number; off_reason: string | null; last_status: number | null; last_attempt_ms: number | null }[];
  deliveries: { id: number; webhook_id: number; event: string; submission_id: number | null; state: "pending" | "sent" | "failed" | "dropped"; attempts: number; last_status: number | null; last_error: string | null; created_ms: number }[];
}

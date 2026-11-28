export interface ReviewHome {
  q: string;
  users: { username: string; display_name: string | null; slack_id: string | null; role: string; trust: string; created: string }[];
  top: { username: string; name: string | null; href: string; focus: string; agent: string; trust: string; public: boolean; signals: number }[];
  days: number;
}

interface Segment { left: string; width: string; color: string; title: string }
interface AgentSpan { start: string; end: string; length: string; project: string; device: string }
interface Span extends AgentSpan { class: string; color: string; rule: string; counted: boolean }
export interface ReviewDay {
  id: string; label: string; total: string;
  focus: Segment[]; muted: Segment[]; outside: Segment[]; agent: Segment[]; agent_muted: Segment[];
  ticks: { left: string; title: string }[]; rows: Span[]; agents: AgentSpan[]; more: number;
}
export interface Breakdown { label: string; href: string | null; color: string | null; pct: string; time: string }
export interface ReviewPerson {
  name: string; username: string; slack_id: string | null; role: string; trust: string; created: string;
  timezone: string; public: boolean; projects_value: string; known_projects: string[]; from: string; to: string;
  range: string; program: boolean; cut: boolean; max_days: number; api_path: string; back: string;
  official: string; official_secs: number; agent: string; input: string; heartbeats: [string, number] | null;
  not_counted: string; filtered: boolean;
  signals: { id: string; level: string; title: string; explanation: string; evidence: { day: string | null; text: string }[]; more: number }[];
  days: ReviewDay[]; by_project: Breakdown[]; by_class: Breakdown[];
  commits: { when: string; project: string; short: string; url: string | null; files: number; added: number; removed: number;
    via: string | null; git_date: string | null; made_by: string | null; agent: [number, number, string] | null;
    more_files: number; changes: { path: string; added: number; removed: number; agent: [number, number] | null }[] }[];
  commit_count: number; commit_lines: number; commits_more: number; per_hour: [string, string] | null; agent_share: [string, string] | null;
  devices: { name: string; os: string; version: string | null; focus: string; idle: string; focus_blind: boolean; idle_blind: boolean;
    first: string; last: string; events: number; seen: string; revoked: string | null }[];
  trust_options: string[]; trust_locked: string | null; trust_history: { at: string; actor: string; from: string; to: string; reason: string }[];
  reason_max: number; notes: { at: string; author: string; body: string }[]; note_max: number;
}

export interface ReviewGitHub {
  username: string; name: string; range: string; timezone: string; filtered: boolean; projects_value: string; back: string;
  configured: boolean; repos_capped: boolean; commits_capped: boolean; max_repos: number; max_commits: number; max_history: number;
  repos: { name: string; url: string; error: string | null; matched: number; differ: number; missing: number; history_more: boolean;
    rows: { short: string; url: string; when: string; project: string; added: number; removed: number; label: string; missing: boolean; github: [number, number] | null }[];
    unseen: { short: string; url: string; date: string; who: string | null; added: number; removed: number }[] }[];
}

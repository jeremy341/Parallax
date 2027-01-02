// The shapes of the server's dashboard data, mirrored from `site/src/app/types.ts` (the JSON contract of
// `/api/app/dashboard` and `/api/app/project`). Every duration is in seconds.
// "Counted" time is what the counting rule credited. Agent runtime is separate and is never added to it.
// A field the server does not send means "not reported", which is never the same as zero.

export type ClassId = 'interaction' | 'docs' | 'typing' | 'reading' | 'editing' | 'testing' | 'terminal' | 'bridge' | 'trip' | 'other';

export interface DayTotal {
	date: string; // YYYY-MM-DD in the user's timezone
	counted_s: number;
	agent_s: number;
	/** Counted while an agent turn ran. Not sent for historic daily totals: undefined means "not reported". */
	together_s?: number;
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
	/** The app or editor, as printed. Only this computer's report says. */
	tool?: string;
}

/** A stretch of today, in elapsed hours since the account's day started. */
export interface Period {
	start_h: number;
	end_h: number;
}

/** A project seen twice. `agent_s` is undefined when it is not reported, which is not the same as zero. */
export interface ProjectTotal extends NamedTotal {
	linkable?: boolean;
	repo_url?: string | null;
	repo_suggested?: boolean;
	agent_s?: number;
}

/** A missing field means "not reported", never "none". */
export interface TodayDetail {
	day_start_ts?: number; // unix seconds at the start of the account's local day
	day_end_ts?: number; // unix seconds at the start of the next local day; DST days need not be 24 h
	timezone?: string; // IANA timezone for clock labels
	you?: Period[]; // when there was keyboard or mouse input
	agent?: Period[]; // when an agent turn was running
	projects?: ProjectTotal[]; // today only; `seconds` is counted time
}

export interface Device {
	id: number;
	name: string;
	os: string;
	version: string;
	needs_update?: boolean;
	min_version?: string | null;
	online: boolean;
	last_seen_s_ago: number | null;
	events: number;
	focus_backend: string | null;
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
	/** The part of counted_s that passed while an agent turn ran. Not sent by the server. undefined: not reported. */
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
	today_detail?: TodayDetail;
	classes: ClassTotal[]; // last 30 days, counted, largest first
	languages: NamedTotal[]; // last 30 days, largest first
	today_spans: TodaySpan[]; // sorted by start_h
	devices: Device[];
	/** Set when the numbers are this computer's tracker report, not the account's (see local.ts). */
	local?: LocalInfo;
}

export interface LocalInfo {
	/** The counting rule the installed tracker used. */
	rule: string;
	/** Whether it says which app or editor, and which language, the time was in. */
	labels: boolean;
	/** The first date that was read. */
	since: string;
	/** Agent runtime per date. The history entries don't carry it: the tracker doesn't report it per project. */
	agent_by_date: Record<string, number>;
}

export interface Commit {
	short: string;
	url: string | null;
	at: number; // unix seconds
	files: number;
	added: number;
	removed: number;
}

/** GET /api/app/project?name=<project id> */
export interface Project {
	name: string;
	repo_suggested?: boolean;
	repo_url: string | null; // https only
	hidden: boolean;
	archived?: boolean;
	first_seen: number; // unix seconds
	last_seen: number;
	total_counted_s: number;
	week_counted_s: number;
	/** undefined: not reported. */
	week_agent_s: number | undefined;
	/** Last 30 days: this project's agent ran and nothing was counted. Never added. Left out where not reported. */
	agent_alone_s?: number;
	commit_count: number;
	days: DayTotal[]; // exactly 30 entries, oldest first, today last
	classes: ClassTotal[];
	languages: NamedTotal[];
	/** Counted time by app or editor, last 30 days. Only this computer's report says. */
	apps?: NamedTotal[];
	commits: Commit[]; // newest first, at most 15
}

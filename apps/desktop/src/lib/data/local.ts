// The pages' numbers, built from what the tracker on this computer counted (`local_report`, src-tauri).
// Nothing is counted here: the spans are the tracker's own, and this only adds them up by day, hour, project, kind,
// app or editor and language. An older tracker labels no span with those last two, and agent runtime is known per day
// but not per project.
import { agentName, toolName } from '../pages/agent-apps';
import { addDays, datesIn, fromIso, iso, shiftIso, totalsBy } from './analytics';
import type { Prompts, PromptsQuery } from './extra';
import type { ClassId, ClassTotal, Commit, Dashboard, DayTotal, Entry, Project, TodaySpan } from './types';

export interface LocalSpan {
	start: number; // unix seconds
	end: number;
	project: string | null;
	class: string; // as `parallax report --spans` names it
	/** The agent app or editor, and the language. Missing when the tracker can't say. */
	tool?: string;
	language?: string;
}

export interface LocalReport {
	/** The counting rule the installed tracker used. */
	rule: string;
	/** Whether the installed tracker labels its spans. */
	labels: boolean;
	/** The first date asked about. */
	since: string;
	/** Oldest first; dates with nothing to read are left out. */
	days: { date: string; agent_s: number; agent_alone?: Record<string, number>; spans: LocalSpan[] }[];
	commits: { at: number; project: string | null; sha: string; files: number; added: number; removed: number }[];
	prompts: { date: string; agent: string; prompts: number; words: number }[];
	heard: { agents: Record<string, number>; editors: Record<string, number> };
}

/** The server's streak: days with at least this much counted time, back from today or else from yesterday. */
export const STREAK_SECONDS = 900;
const SHOWN_COMMITS = 15;

// Time in an agent's own window in a browser is observed interaction, as in the other windows.
const KINDS: Record<string, ClassId> = {
	interaction: 'interaction',
	web_agent: 'interaction',
	typing: 'typing',
	reading: 'reading',
	editing: 'editing',
	terminal: 'terminal',
	testing: 'testing',
	docs: 'docs',
	bridge: 'bridge',
	trip: 'trip'
};
const kindOf = (name: string): ClassId => (Object.hasOwn(KINDS, name) ? KINDS[name] : 'other');

/** A span cut at the local clock's hours, so that each piece belongs to one hour of the day. */
function byHour(start: number, end: number): { hour: number; seconds: number }[] {
	const out: { hour: number; seconds: number }[] = [];
	let at = start;
	while (at < end) {
		const d = new Date(at * 1000);
		const into = d.getMinutes() * 60 + d.getSeconds() + (at - Math.floor(at));
		const next = Math.min(end, at + 3600 - into);
		out.push({ hour: d.getHours(), seconds: next - at });
		if (!(next > at)) break;
		at = next;
	}
	return out;
}

/** One entry per date, hour, project, kind, app or editor and language, oldest first. */
export function entriesOf(report: LocalReport, os: string): Entry[] {
	const entries = new Map<string, Entry>();
	for (const day of report.days) {
		for (const span of day.spans) {
			const project = span.project ?? '';
			const kind = kindOf(span.class);
			const editor = span.tool ? toolName(span.tool) : '';
			const language = span.language ?? '';
			for (const { hour, seconds } of byHour(span.start, span.end)) {
				const key = JSON.stringify([day.date, hour, project, kind, editor, language]);
				let entry = entries.get(key);
				if (!entry) {
					entry = { date: day.date, hour, project, language, editor, os, kind, counted_s: 0, agent_s: 0 };
					entries.set(key, entry);
				}
				entry.counted_s += seconds;
			}
		}
	}
	return [...entries.values()].sort((a, b) => a.date.localeCompare(b.date) || a.hour - b.hour);
}

function classTotals(entries: Entry[]): ClassTotal[] {
	return totalsBy(entries, 'kind')
		.filter((t) => t.counted_s > 0)
		.map((t) => ({ id: t.name as ClassId, seconds: t.counted_s }));
}

/** Seconds per language, leaving out the time with none. */
const languageTotals = (entries: Entry[]) =>
	totalsBy(entries, 'language')
		.filter((t) => t.name !== '' && t.counted_s > 0)
		.map((t) => ({ name: t.name, seconds: t.counted_s }));

function dayTotals(dates: string[], entries: Entry[], agent: Record<string, number>): DayTotal[] {
	const counted = new Map<string, number>();
	for (const e of entries) counted.set(e.date, (counted.get(e.date) ?? 0) + e.counted_s);
	return dates.map((date) => ({ date, counted_s: counted.get(date) ?? 0, agent_s: agent[date] ?? 0 }));
}

export function streakOf(counted: Map<string, number>, today: string): number {
	const qualifies = (date: string) => (counted.get(date) ?? 0) >= STREAK_SECONDS;
	let date = qualifies(today) ? today : shiftIso(today, -1);
	let days = 0;
	while (qualifies(date)) {
		days++;
		date = shiftIso(date, -1);
	}
	return days;
}

const agentByDate = (report: LocalReport) => Object.fromEntries(report.days.map((d) => [d.date, d.agent_s]));

export function localDashboard(report: LocalReport, now: Date, os: string): Dashboard {
	const today = iso(now);
	const history = entriesOf(report, os);
	const agent = agentByDate(report);
	const dates30 = datesIn('30', today);
	const last30 = history.filter((e) => e.date >= dates30[0]);
	const days = dayTotals(dates30, history, agent);
	const week = days.slice(-7).reduce((s, d) => ({ counted_s: s.counted_s + d.counted_s, agent_s: s.agent_s + d.agent_s }), { counted_s: 0, agent_s: 0 });

	const midnight = fromIso(today).getTime() / 1000;
	const spans: TodaySpan[] = (report.days.find((d) => d.date === today)?.spans ?? [])
		.map((s) => ({
			start_h: (s.start - midnight) / 3600,
			end_h: (s.end - midnight) / 3600,
			class: kindOf(s.class),
			project: s.project ?? '',
			...(s.tool ? { tool: toolName(s.tool) } : {})
		}))
		.sort((a, b) => a.start_h - b.start_h);

	const projects = (entries: Entry[]) =>
		totalsBy(entries, 'project')
			.filter((t) => t.counted_s > 0)
			.map((t) => ({ name: t.name, seconds: t.counted_s, linkable: t.name !== '' }));

	const byDate = new Map<string, number>();
	for (const e of history) byDate.set(e.date, (byDate.get(e.date) ?? 0) + e.counted_s);

	return {
		history,
		generated_at: Math.floor(now.getTime() / 1000),
		today: days[days.length - 1],
		week,
		all_time_counted_s: history.reduce((s, e) => s + e.counted_s, 0),
		streak_days: streakOf(byDate, today),
		days,
		projects: projects(last30),
		today_detail: {
			day_start_ts: midnight,
			day_end_ts: addDays(fromIso(today), 1).getTime() / 1000,
			timezone: Intl.DateTimeFormat().resolvedOptions().timeZone,
			projects: projects(history.filter((e) => e.date === today))
		},
		classes: classTotals(last30),
		languages: languageTotals(last30),
		today_spans: spans,
		devices: [],
		local: { rule: report.rule, labels: report.labels, since: report.since, agent_by_date: agent }
	};
}

/** One project's page, or undefined when nothing was counted for it in the report. */
export function localProject(report: LocalReport, name: string, now: Date, os: string): Project | undefined {
	const today = iso(now);
	const entries = entriesOf(report, os).filter((e) => e.project === name);
	if (name === '' || entries.length === 0) return undefined;
	const spans = report.days.flatMap((d) => d.spans.filter((s) => s.project === name));
	const dates30 = datesIn('30', today);
	const days = dayTotals(dates30, entries, {});
	const last30 = entries.filter((e) => e.date >= dates30[0]);
	const commits = report.commits.filter((c) => c.project === name);
	// An older tracker doesn't say how long agents ran alone: then it is unknown, not zero.
	const month = report.days.filter((d) => d.date >= dates30[0]);
	const alone = month.every((d) => d.agent_alone) ? month.reduce((s, d) => s + (d.agent_alone?.[name] ?? 0), 0) : undefined;
	return {
		name,
		repo_url: null,
		hidden: false,
		first_seen: Math.floor(Math.min(...spans.map((s) => s.start))),
		last_seen: Math.floor(Math.max(...spans.map((s) => s.end))),
		total_counted_s: entries.reduce((s, e) => s + e.counted_s, 0),
		week_counted_s: days.slice(-7).reduce((s, d) => s + d.counted_s, 0),
		week_agent_s: undefined,
		agent_alone_s: alone,
		commit_count: commits.length,
		days,
		classes: classTotals(last30),
		// With the time that has no name, so both add up to the counted time.
		apps: totalsBy(last30, 'editor').filter((t) => t.counted_s > 0).map((t) => ({ name: t.name, seconds: t.counted_s })),
		languages: totalsBy(last30, 'language').filter((t) => t.counted_s > 0).map((t) => ({ name: t.name, seconds: t.counted_s })),
		commits: commits.slice(0, SHOWN_COMMITS).map(
			(c): Commit => ({ short: c.sha.slice(0, 7), url: null, at: c.at, files: c.files, added: c.added, removed: c.removed })
		)
	};
}

/** Prompt and word counts from this computer's log. The text of a prompt is never in it. */
export function localPrompts(report: LocalReport, { days }: PromptsQuery, now: Date): Prompts {
	const today = iso(now);
	const dates = Array.from({ length: Math.max(1, days) }, (_, i) => shiftIso(today, i - (Math.max(1, days) - 1)));
	const wanted = new Set(dates);
	const rows = report.prompts.filter((p) => wanted.has(p.date));
	const total = rows.reduce((n, p) => n + p.prompts, 0);
	const words = rows.reduce((n, p) => n + p.words, 0);
	// Under the printed name: two ids can be one app.
	const perTool = new Map<string, number>();
	const perDay = new Map<string, Record<string, number>>();
	for (const row of rows) {
		const name = agentName(row.agent);
		perTool.set(name, (perTool.get(name) ?? 0) + row.prompts);
		const day = perDay.get(row.date) ?? {};
		day[name] = (day[name] ?? 0) + row.prompts;
		perDay.set(row.date, day);
	}
	return {
		generated_at: Math.floor(now.getTime() / 1000),
		from: dates[0],
		to: today,
		project: null,
		reported: true,
		total_prompts: total,
		avg_words: total === 0 ? null : words / total,
		per_tool: [...perTool].map(([name, prompts]) => ({ id: name, name, prompts })),
		per_day: dates.map((date) => {
			const tools = perDay.get(date) ?? {};
			return { date, prompts: Object.values(tools).reduce((n, v) => n + v, 0), tools };
		})
	};
}

export interface Heard {
	name: string;
	/** unix seconds of the newest event */
	at: number;
}

const plain = (name: string) => name.toLowerCase().replace(/[^a-z0-9]/g, '');

/** What reported, newest first, under the names this app prints. `known` is matched ignoring case and punctuation. */
export function heardFrom(seen: Record<string, number>, known: readonly string[], name: (id: string) => string = (id) => id): Heard[] {
	const byPlain = new Map(known.map((k) => [plain(k), k]));
	const newest = new Map<string, number>();
	for (const [id, at] of Object.entries(seen)) {
		const shown = byPlain.get(plain(name(id))) ?? name(id);
		newest.set(shown, Math.max(at, newest.get(shown) ?? 0));
	}
	return [...newest].map(([shown, at]) => ({ name: shown, at })).sort((a, b) => b.at - a.at || a.name.localeCompare(b.name));
}

/** "today", "yesterday" or "5 days ago", by the local calendar. */
export function daysAgo(at: number, now: Date): string {
	const then = fromIso(iso(new Date(at * 1000)));
	const days = Math.round((fromIso(iso(now)).getTime() - then.getTime()) / 86_400_000);
	return days <= 0 ? 'today' : days === 1 ? 'yesterday' : `${days} days ago`;
}

// SAMPLE DATA. Everything in this file is invented, deterministic and only ever shown with a "Sample data" marker.
// It has the same shape as the server's dashboard (see types.ts) so the pages cannot tell the difference, which
// also means it never contains a field the real server does not send (no `together_s`, no per-span `project`).
// The same date always gives the same numbers: the generator is seeded from the date and the project name.
import { addDays, fromIso, iso, perDay, shiftIso, totalsBy, weekdayIndex } from './analytics';
import { mergePeriods } from './activity';
import type { ClassId, ClassTotal, Commit, Dashboard, Device, Entry, NamedTotal, Period, Project, TodayDetail, TodaySpan } from './types';

export type Scenario =
	| 'full' // a year of sample history and a day in progress
	| 'empty' // a new account: nothing recorded yet
	| 'no-history' // an older server: daily summaries only, no hourly history
	| 'no-agent-times'; // the server does not report when the agent ran

export const SCENARIOS: Scenario[] = ['full', 'empty', 'no-history', 'no-agent-times'];

/** The sample day is frozen at this time, so the sample never shows a future minute. */
export const SAMPLE_NOW_MIN = 16 * 60 + 40;

function hash(text: string): number {
	let h = 2166136261;
	for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 16777619);
	return h >>> 0;
}
function rng(seed: string) {
	let a = hash(seed);
	return () => {
		a = (a + 0x6d2b79f5) | 0;
		let t = Math.imul(a ^ (a >>> 15), 1 | a);
		t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
		return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
	};
}

interface SampleProject {
	name: string;
	language: string;
	editor: string;
	weight: number;
}
const PROJECTS: SampleProject[] = [
	{ name: 'tracker-daemon', language: 'Rust', editor: 'VS Code', weight: 3.2 },
	{ name: 'web-dashboard', language: 'TypeScript', editor: 'Cursor', weight: 2.6 },
	{ name: 'desktop-shell', language: 'Svelte', editor: 'VS Code', weight: 2.0 },
	{ name: 'data-notebooks', language: 'Python', editor: 'Neovim', weight: 1.2 },
	{ name: 'cli-tools', language: 'Go', editor: 'Neovim', weight: 0.9 },
	{ name: 'dotfiles', language: 'Lua', editor: 'Neovim', weight: 0.5 },
	{ name: 'notes-site', language: 'Markdown', editor: 'VS Code', weight: 0.5 },
	{ name: '', language: '', editor: '', weight: 0.25 } // time with no project
];
const languageOf = new Map(PROJECTS.map((p) => [p.name, p]));

// Hour-of-day weights: a late-morning peak, a dip after lunch, a second peak mid-afternoon, a small evening tail.
const HOUR_WEIGHT = [0, 0, 0, 0, 0, 0, 0.05, 0.25, 0.8, 1.6, 2.4, 2.6, 1.2, 1.1, 2.0, 2.4, 2.0, 1.2, 0.5, 0.35, 0.7, 0.8, 0.4, 0.1];
const KINDS: [ClassId, number][] = [
	['interaction', 0.34],
	['editing', 0.2],
	['reading', 0.13],
	['bridge', 0.12],
	['typing', 0.07],
	['testing', 0.05],
	['terminal', 0.05],
	['docs', 0.025],
	['trip', 0.015]
];

function pick<T>(items: [T, number][], r: number): T {
	let at = r * items.reduce((s, [, w]) => s + w, 0);
	for (const [item, w] of items) {
		at -= w;
		if (at <= 0) return item;
	}
	return items[items.length - 1][0];
}

function osFor(date: string, hour: number): string {
	const r = rng(`os:${date}`)();
	if (weekdayIndex(date) >= 5) return r < 0.6 ? 'linux' : 'windows';
	return hour >= 19 ? (r < 0.5 ? 'linux' : 'windows') : r < 0.12 ? 'macos' : 'windows';
}

/** One past day: entries by hour, project and kind. Days off and a break are real zeros, not gaps in the data. */
function pastDay(date: string, daysAgo: number): Entry[] {
	const rand = rng(`day:${date}`);
	const wd = weekdayIndex(date);
	const onBreak = daysAgo >= 118 && daysAgo <= 127; // a sample holiday
	const base = wd < 5 ? 5.2 : wd === 5 ? 1.7 : 0.9;
	const off = rand() < (wd < 5 ? 0.1 : 0.4);
	if (onBreak || off) return [];
	const target = base * (0.55 + rand() * 0.8) * 3600;
	// Which projects are in focus changes week by week, so the weekly chart has a story.
	const weekIndex = Math.floor(daysAgo / 7);
	const focus = PROJECTS.map((p, i) => ({ p, w: p.weight * (0.35 + 1.4 * rng(`focus:${weekIndex}:${i}`)()) }));
	const weights = HOUR_WEIGHT.map((w) => w * (0.6 + rand() * 0.9));
	const sum = weights.reduce((s, w) => s + w, 0);
	const out: Entry[] = [];
	const agentShare = Math.min(0.55, 0.06 + (365 - daysAgo) / 365 * 0.4); // agents appear more as the year goes on
	for (let hour = 0; hour < 24; hour++) {
		const slice = Math.min(3300, (weights[hour] / sum) * target);
		if (slice < 90) continue;
		const projectCount = rand() < 0.3 ? 2 : 1;
		for (let n = 0; n < projectCount; n++) {
			const project = pick(focus.map(({ p, w }) => [p, w] as [SampleProject, number]), rand());
			const part = Math.round(slice / projectCount);
			const kinds = new Map<ClassId, number>();
			let left = part;
			for (let k = 0; k < 3; k++) {
				const kind = pick(KINDS, rand());
				const take = k === 2 ? left : Math.round(left * (0.35 + rand() * 0.4));
				kinds.set(kind, (kinds.get(kind) ?? 0) + take);
				left -= take;
			}
			let agentLeft = Math.round(Math.min(2800, part * agentShare * (0.4 + rand() * 1.6)));
			for (const [kind, counted] of kinds) {
				if (counted <= 0) continue;
				const agent = agentLeft;
				agentLeft = 0; // agent runtime is carried by one entry of the slice
				out.push({ date, hour, project: project.name, language: project.language, editor: project.editor, os: osFor(date, hour), kind, counted_s: counted, agent_s: agent });
			}
		}
	}
	return out;
}

const m = (h: number, min: number) => h * 60 + min;
/** The sample day in progress, authored in whole minutes: [start, end, kind, project]. */
const TODAY_SPANS: [number, number, ClassId, string][] = [
	[m(8, 52), m(9, 6), 'terminal', 'tracker-daemon'],
	[m(9, 6), m(9, 41), 'interaction', 'tracker-daemon'],
	[m(9, 41), m(10, 12), 'editing', 'tracker-daemon'],
	[m(10, 12), m(10, 19), 'bridge', 'tracker-daemon'],
	[m(10, 19), m(10, 52), 'reading', 'web-dashboard'],
	[m(10, 52), m(11, 38), 'interaction', 'web-dashboard'],
	[m(11, 38), m(11, 54), 'typing', 'web-dashboard'],
	[m(11, 54), m(12, 31), 'editing', 'desktop-shell'],
	[m(13, 34), m(14, 2), 'docs', 'desktop-shell'],
	[m(14, 2), m(14, 29), 'interaction', 'desktop-shell'],
	[m(14, 29), m(14, 36), 'trip', 'desktop-shell'],
	[m(14, 36), m(15, 8), 'reading', 'desktop-shell'],
	[m(15, 8), m(15, 40), 'editing', 'desktop-shell'],
	[m(15, 40), m(15, 52), 'testing', 'desktop-shell'],
	[m(15, 52), m(16, 21), 'interaction', 'desktop-shell'],
	[m(16, 21), m(16, 40), 'typing', 'desktop-shell']
];
/** When an agent turn ran today (it overlaps counted time in places and runs alone in others). */
const TODAY_AGENT: [number, number][] = [
	[m(9, 12), m(9, 38)],
	[m(10, 22), m(11, 9)],
	[m(11, 40), m(11, 52)],
	[m(13, 50), m(14, 27)],
	[m(14, 38), m(15, 6)],
	[m(15, 54), m(16, 36)]
];
const TODAY_INPUT: [number, number][] = [
	[m(8, 54), m(9, 40)],
	[m(9, 43), m(10, 10)],
	[m(10, 44), m(11, 37)],
	[m(11, 56), m(12, 29)],
	[m(13, 36), m(14, 28)],
	[m(14, 40), m(15, 38)],
	[m(15, 42), m(16, 39)]
];
const toPeriods = (list: [number, number][]): Period[] => list.map(([a, b]) => ({ start_h: a / 60, end_h: b / 60 }));

function todayEntries(date: string): { spans: TodaySpan[]; entries: Entry[]; agent: Period[]; you: Period[] } {
	const spans: TodaySpan[] = TODAY_SPANS.map(([a, b, kind]) => ({ start_h: a / 60, end_h: b / 60, class: kind }));
	const entries: Entry[] = [];
	for (const [a, b, kind, project] of TODAY_SPANS) {
		const info = languageOf.get(project)!;
		for (let hour = Math.floor(a / 60); hour <= Math.floor((b - 1) / 60); hour++) {
			const seconds = (Math.min(b, (hour + 1) * 60) - Math.max(a, hour * 60)) * 60;
			entries.push({ date, hour, project, language: info.language, editor: info.editor, os: 'windows', kind, counted_s: seconds, agent_s: 0 });
		}
	}
	// Agent runtime goes to the project being worked on at that time, one entry per hour.
	for (const [a, b] of TODAY_AGENT) {
		for (let hour = Math.floor(a / 60); hour <= Math.floor((b - 1) / 60); hour++) {
			const seconds = (Math.min(b, (hour + 1) * 60) - Math.max(a, hour * 60)) * 60;
			const at = Math.max(a, hour * 60);
			const span = TODAY_SPANS.find(([x, y]) => x <= at && at < y) ?? TODAY_SPANS.find(([, y]) => y > at) ?? TODAY_SPANS[0];
			const target = entries.find((e) => e.hour === hour && e.project === span[3]) ?? entries.find((e) => e.hour === hour);
			if (target) target.agent_s += seconds;
		}
	}
	return { spans, entries, agent: mergePeriods(toPeriods(TODAY_AGENT)), you: mergePeriods(toPeriods(TODAY_INPUT)) };
}

function totals(entries: Entry[], key: 'project' | 'language'): NamedTotal[] {
	return totalsBy(entries, key).map((t) => ({ name: t.name, seconds: t.counted_s })).filter((t) => t.seconds > 0);
}
function classTotals(entries: Entry[]): ClassTotal[] {
	return totalsBy(entries, 'kind').map((t) => ({ id: t.name as ClassId, seconds: t.counted_s })).filter((t) => t.seconds > 0);
}

const localTimezone = () => {
	try {
		return Intl.DateTimeFormat().resolvedOptions().timeZone || undefined;
	} catch {
		return undefined;
	}
};

/** The local calendar date of "now". */
export const localToday = () => iso(new Date());

export function buildSampleDashboard(today: string, scenario: Scenario = 'full'): Dashboard {
	const nowTs = Math.floor(fromIso(today).getTime() / 1000) + SAMPLE_NOW_MIN * 60;
	const devices: Device[] = [
		{ id: 1, name: 'Sample laptop', os: 'windows', version: '0.0.0-sample', online: true, last_seen_s_ago: 20, events: 18420, focus_backend: 'win32', idle_backend: 'win32' },
		{ id: 2, name: 'Sample desktop', os: 'linux', version: '0.0.0-sample', online: false, last_seen_s_ago: 3 * 86400, events: 9630, focus_backend: 'none', idle_backend: 'x11' }
	];
	const emptyDays = perDay([], Array.from({ length: 30 }, (_, i) => shiftIso(today, i - 29)));
	if (scenario === 'empty') {
		return {
			history: [], generated_at: nowTs, today: { date: today, counted_s: 0, agent_s: 0 }, week: { counted_s: 0, agent_s: 0 },
			all_time_counted_s: 0, streak_days: 0, days: emptyDays, projects: [], classes: [], languages: [], today_spans: [], devices: []
		};
	}

	const day = todayEntries(today);
	const history: Entry[] = [];
	for (let ago = 364; ago >= 1; ago--) history.push(...pastDay(shiftIso(today, -ago), ago));
	history.push(...day.entries);

	const dates30 = Array.from({ length: 30 }, (_, i) => shiftIso(today, i - 29));
	const last30 = history.filter((e) => e.date >= dates30[0]);
	const days = perDay(history, dates30);
	const week = days.slice(-7).reduce((s, d) => ({ counted_s: s.counted_s + d.counted_s, agent_s: s.agent_s + d.agent_s }), { counted_s: 0, agent_s: 0 });
	let streak = 0;
	for (let i = days.length - 1; i >= 0 && days[i].counted_s > 0; i--) streak++;

	const todayRows = history.filter((e) => e.date === today);
	const detail: TodayDetail = {
		day_start_ts: Math.floor(fromIso(today).getTime() / 1000),
		day_end_ts: Math.floor(addDays(fromIso(today), 1).getTime() / 1000),
		timezone: localTimezone(),
		projects: totalsBy(todayRows, 'project').map((t) => ({ name: t.name, seconds: t.counted_s, agent_s: t.agent_s })).filter((p) => p.seconds > 0 || (p.agent_s ?? 0) > 0)
	};
	if (scenario !== 'no-agent-times') {
		detail.you = day.you;
		detail.agent = day.agent;
	}

	return {
		history: scenario === 'no-history' ? undefined : history,
		generated_at: nowTs,
		today: days[days.length - 1],
		week,
		all_time_counted_s: history.reduce((s, e) => s + e.counted_s, 0),
		streak_days: streak,
		days,
		projects: totalsBy(last30, 'project').map((t) => ({ name: t.name, seconds: t.counted_s, agent_s: t.agent_s, linkable: t.name !== '' })).filter((p) => p.seconds > 0 || (p.agent_s ?? 0) > 0),
		today_detail: detail,
		classes: classTotals(last30),
		languages: totals(last30, 'language'),
		today_spans: day.spans,
		devices
	};
}

/** A sample project page, derived from the same history. Commits are invented (no link, no repository). */
export function buildSampleProject(name: string, today: string, scenario: Scenario = 'full'): Project | undefined {
	// The project endpoint does not depend on the dashboard sending history, so "no-history" keeps its projects.
	const dash = buildSampleDashboard(today, scenario === 'no-history' ? 'full' : scenario);
	const rows = (dash.history ?? []).filter((e) => e.project === name);
	if (!dash.history || rows.length === 0 || name === '') return undefined;
	const dates30 = dash.days.map((d) => d.date);
	const dates = [...new Set(rows.map((e) => e.date))].sort();
	const rand = rng(`commits:${name}`);
	const hex = () => Math.floor(rand() * 0xfffffff).toString(16).padStart(7, '0');
	const recent = dates.slice(-15).reverse();
	const commits: Commit[] = recent.slice(0, Math.min(10, recent.length)).map((d, i) => ({
		short: hex(),
		url: null,
		at: Math.floor(fromIso(d).getTime() / 1000) + (10 + (i % 7)) * 3600,
		files: 1 + Math.floor(rand() * 9),
		added: 4 + Math.floor(rand() * 180),
		removed: Math.floor(rand() * 70)
	}));
	const last30 = rows.filter((e) => e.date >= dates30[0]);
	const week = perDay(rows, dates30).slice(-7);
	return {
		name,
		repo_url: null,
		hidden: false,
		archived: false,
		first_seen: Math.floor(fromIso(dates[0]).getTime() / 1000),
		last_seen: Math.floor(fromIso(dates[dates.length - 1]).getTime() / 1000),
		total_counted_s: rows.reduce((s, e) => s + e.counted_s, 0),
		week_counted_s: week.reduce((s, d) => s + d.counted_s, 0),
		week_agent_s: week.reduce((s, d) => s + d.agent_s, 0),
		commit_count: commits.length * 6,
		days: perDay(rows, dates30),
		classes: classTotals(last30),
		languages: totals(last30, 'language'),
		commits
	};
}

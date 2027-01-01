// Keep invented dashboard values here so pages share one sample source; demo pages label the data as sample data.
import { datesIn, fromIso, iso, perDay, total, totalsBy } from "./analytics.ts";
import { lengthSeconds, segments } from "./day.ts";
import type { AiUsage, Timed, Tokens } from "./ai-usage.ts";
import type { Board, BoardList, Invite } from "./boards.ts";
import type { Hiding, Recap } from "./recap.ts";
import type { TagTotals } from "./project-labels.ts";
import type { ProjectBranches, ProjectCommits } from "./project-time.ts";
import type { Focus, Level, Levels, Milestone } from "./levels.ts";
import type { GoalHistory, GoalList, GoalScope, PastPeriod } from "./goal-rules.ts";
import type { ReplayDay } from "./replay.ts";
import type { ClassId, ClassTotal, Dashboard, DayTotal, Entry, Me, Period, Project, ProjectTotal, Prompts, TodaySpan, Week, WindowDays } from "./types";

const H = 3600;

function days(scale: number): DayTotal[] {
  const out: DayTotal[] = [];
  const end = new Date();
  for (let i = 29; i >= 0; i--) {
    const d = new Date(end.getFullYear(), end.getMonth(), end.getDate() - i);
    const date = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
    const wave = (i * 7) % 11; // fixed pattern, so the sample never changes between reloads
    out.push({ date, counted_s: wave < 2 ? 0 : Math.round(wave * 0.35 * H * scale), agent_s: wave < 2 ? 0 : Math.round(((wave * 3) % 13) * 0.4 * H * scale) });
  }
  return out;
}

const sum = (list: DayTotal[], key: "counted_s" | "agent_s") => list.reduce((total, d) => total + d[key], 0);

function classes(total: number): ClassTotal[] {
  const share: [ClassTotal["id"], number][] = [["editing", 0.42], ["reading", 0.19], ["typing", 0.12], ["terminal", 0.13], ["testing", 0.10], ["bridge", 0.04]];
  return share.map(([id, part]) => ({ id, seconds: Math.round(total * part) }));
}

export const sampleMe = (): Me => ({
  user: { username: "sample", display_name: "Sample Person", avatar: null, role: "user", timezone: "UTC", is_public: false },
  csrf: "sample",
});

export interface SampleLeaderboardRow {
  rank: number;
  username: string;
  name: string;
  counted_s: number;
  streak_days: number;
}

export function sampleLeaderboard(period: "today" | "week" | "month", find = ""): SampleLeaderboardRow[] {
  const rows: SampleLeaderboardRow[] = [
    { rank: 1, username: "sample-person", name: "Sample Person", counted_s: 15840, streak_days: 8 },
    { rank: 2, username: "sample-river", name: "Sample River", counted_s: 12360, streak_days: 3 },
    { rank: 3, username: "sample-jules", name: "Sample Jules", counted_s: 9420, streak_days: 1 },
  ];
  const scale = period === "today" ? 1 : period === "week" ? 4 : 15;
  const wanted = find.toLowerCase();
  return rows.filter((row) => `${row.name} ${row.username}`.toLowerCase().includes(wanted)).map((row) => ({ ...row, counted_s: row.counted_s * scale }));
}

const GAME = "sample/game-port";
const SITE = "sample/website";

// Today, as spans. Counted work includes estimated writing and reading intervals and
// excludes some unclassified input. The agent also runs on its own.
const period = (start_h: number, end_h: number): Period => ({ start_h, end_h });
const YOU = [period(8.0, 8.55), period(8.62, 9.4), period(9.44, 9.6), period(10.15, 11.5), period(11.6, 11.75), period(13.1, 13.4), period(14.0, 14.35), period(16.5, 17.95)];
const AGENT: (Period & { project: string })[] = [
  { ...period(8.55, 9.05), project: GAME },
  { ...period(9.62, 10.2), project: GAME },
  { ...period(10.8, 11.4), project: GAME },
  { ...period(12.0, 13.05), project: GAME },
  { ...period(14.3, 15.3), project: SITE },
  { ...period(17.0, 17.4), project: SITE },
];
const counted = (start_h: number, end_h: number, kind: ClassId, project: string): TodaySpan => ({ start_h, end_h, class: kind, project });
const COUNTED = [
  counted(8.1, 8.25, "typing", GAME),
  counted(8.25, 8.55, "reading", GAME),
  counted(8.62, 9.4, "editing", GAME),
  counted(9.4, 9.41, "reading", GAME),
  counted(9.44, 9.6, "terminal", GAME),
  counted(10.2, 11.5, "editing", GAME),
  counted(14.0, 14.3, "testing", SITE),
  counted(16.5, 17.9, "terminal", SITE),
];

function todayProjects(): ProjectTotal[] {
  return [GAME, SITE]
    .map((name) => ({ name, seconds: lengthSeconds(COUNTED.filter((p) => p.project === name)), agent_s: lengthSeconds(AGENT.filter((p) => p.project === name)) }))
    .sort((a, b) => b.seconds - a.seconds);
}

const LOOK: Record<string, { language: string; editor: string }[]> = {
  [GAME]: [{ language: "Rust", editor: "VS Code" }, { language: "TypeScript", editor: "VS Code" }],
  [SITE]: [{ language: "TypeScript", editor: "Cursor" }, { language: "CSS", editor: "Cursor" }],
  "sample/robot-firmware": [{ language: "C++", editor: "Neovim" }, { language: "Python", editor: "Neovim" }],
  "": [{ language: "", editor: "" }],
};
const KINDS: ClassId[] = ["editing", "typing", "reading", "terminal", "editing", "testing", "reading", "terminal"];

const LABELS: Record<string, { color: string; description: string; tags: string[] }> = {
  [GAME]: { color: "teal", description: "An old game, ported to Rust", tags: ["game", "rust"] },
  [SITE]: { color: "purple", description: "The page that says what we do", tags: ["web"] },
  "sample/robot-firmware": { color: "blue", description: "", tags: ["game", "hardware"] },
};
export const sampleLabels = (name: string) => LABELS[name] ?? { color: "", description: "", tags: [] };

export function sampleTagTotals(from: string, to: string): TagTotals {
  const variant = typeof window === "undefined" ? null : new URLSearchParams(window.location.search).get("demo");
  const entries = variant === "empty" ? [] : history(iso(new Date())).filter((e) => e.date >= from && e.date <= to);
  const sum = (list: Entry[]) => list.reduce((a, e) => a + e.counted_s, 0);
  const tags = [...new Set(Object.values(LABELS).flatMap((l) => l.tags))].map((tag) => {
    const mine = entries.filter((e) => LABELS[e.project]?.tags.includes(tag));
    return { tag, counted_s: sum(mine), projects: [...new Set(mine.map((e) => e.project))] };
  }).filter((t) => t.counted_s > 0).sort((a, b) => b.counted_s - a.counted_s);
  return { total_s: sum(entries), untagged_s: sum(entries.filter((e) => !LABELS[e.project])), tags };
}

/** Splits a span at the hour marks. Rounding the two ends, not the length, keeps the pieces adding up exactly. */
function byHour(span: Period): { hour: number; seconds: number }[] {
  const out: { hour: number; seconds: number }[] = [];
  for (let hour = Math.floor(span.start_h); hour < span.end_h; hour++) {
    const seconds = Math.round(Math.min(span.end_h, hour + 1) * 3600) - Math.round(Math.max(span.start_h, hour) * 3600);
    if (seconds > 0) out.push({ hour, seconds });
  }
  return out;
}

/** The made-up days are worked in four parts of the day. A block of work starts in one of the hours of its part. */
const PARTS = [[7, 8, 9, 10], [12, 13], [15, 16, 17], [19, 20, 21, 22]];

/**
 * One block of made-up work as one or two hourly rows, so that no hour holds more than 60 minutes of counted time
 * or of agent runtime. Both parts add up to the block, and together_s stays within both counted_s and agent_s.
 */
function hourly(counted_s: number, agent_s: number, together_s: number) {
  const t1 = Math.min(together_s, H);
  const c1 = t1 + Math.min(counted_s - together_s, H - t1);
  const a1 = t1 + Math.min(agent_s - together_s, H - t1);
  const rows = [{ counted_s: c1, agent_s: a1, together_s: t1 }];
  if (counted_s > c1 || agent_s > a1) rows.push({ counted_s: counted_s - c1, agent_s: agent_s - a1, together_s: together_s - t1 });
  return rows;
}

/** A year of made-up history. The pattern is fixed, so the sample never changes between reloads. */
function history(today: string): Entry[] {
  const out: Entry[] = [];
  const dates = datesIn("365", today);
  dates.slice(0, -1).forEach((date, i) => {
    const age = dates.length - 1 - i;
    const weekday = fromIso(date).getDay();
    const wave = (age * 7) % 11;
    if (wave < 2 || (weekday === 0 && age > 7 && age % 3 !== 0)) return; // quieter Sundays, not empty ones
    const projects = [GAME, SITE, "sample/robot-firmware", ""];
    for (let block = 0; block < 2 + (wave % 3); block++) {
      const project = projects[(age + block * block) % 7 === 0 ? 2 : (Math.floor(age / 3) + block) % (block === 3 ? 4 : 2)];
      const look = LOOK[project][(age + block) % LOOK[project].length];
      const minutes = 18 + ((age * 13 + block * 29) % 55);
      const counted_s = minutes * 60;
      const agent_s = project === "" ? 0 : ((age * 17 + block * 11) % 70) * 60;
      // The made-up part of the counted time that overlapped the agent: never more than either.
      const together_s = Math.round((Math.min(counted_s, agent_s) * ((age * 7 + block * 3) % 10)) / 10);
      // Each block takes its own part of the day, so a day never uses an hour twice. The pattern is fixed.
      const part = PARTS[(age + block) % PARTS.length];
      const first = part[(age * 5 + block * 3) % part.length];
      hourly(counted_s, agent_s, together_s).forEach((row, i) =>
        out.push({
          date,
          hour: first + i,
          project,
          ...look,
          os: project === "sample/robot-firmware" ? "linux" : "windows",
          kind: KINDS[(age + block * 3) % KINDS.length],
          ...row,
        }),
      );
    }
  });
  // Today is cut where counted time or the agent changes, so each row is wholly one of the three categories and
  // today's history agrees with today's spans. In this sample the two sides of an overlap are in the same project.
  for (const segment of segments(COUNTED, undefined, AGENT)) {
    const span = segment.counted;
    const project = span?.project ?? AGENT.find((p) => p.start_h <= segment.start_h && segment.start_h < p.end_h)?.project ?? "";
    for (const p of byHour(segment)) {
      out.push({
        date: today, hour: p.hour, project, ...LOOK[project][0], os: "windows", kind: span?.class ?? "other",
        counted_s: span ? p.seconds : 0,
        agent_s: segment.agent ? p.seconds : 0,
        together_s: span && segment.agent ? p.seconds : 0,
      });
    }
  }
  return out;
}

/** `?demo=empty` shows a brand-new account; `?demo=today-only` shows only what today's server sends. */
function emptyDashboard(): Dashboard {
  const zeros = days(0);
  return {
    generated_at: Math.floor(Date.now() / 1000), today: zeros[zeros.length - 1], week: { counted_s: 0, agent_s: 0 },
    all_time_counted_s: 0, streak_days: 0, days: zeros, projects: [], classes: [], languages: [], today_spans: [], devices: [], history: [],
    today_detail: { you: [], agent: [], projects: [] }, // reported, and nothing in it: zeros, not "not reported"
  };
}

export function sampleDashboard(): Dashboard {
  const variant = new URLSearchParams(window.location.search).get("demo");
  if (variant === "empty") return emptyDashboard();
  const full = fullDashboard();
  if (variant !== "today-only") return full;
  return {
    ...full,
    history: undefined,
    today_detail: undefined,
    today: { date: full.today.date, counted_s: full.today.counted_s, agent_s: full.today.agent_s },
    days: full.days.map(({ date, counted_s, agent_s }) => ({ date, counted_s, agent_s })),
    projects: full.projects.map(({ name, seconds }) => ({ name, seconds })),
    today_spans: full.today_spans.map(({ start_h, end_h, class: kind }) => ({ start_h, end_h, class: kind })),
  };
}

function fullDashboard(): Dashboard {
  const today = iso(new Date());
  const entries = history(today);
  const month = new Set(datesIn("30", today));
  const recent = entries.filter((e) => month.has(e.date));
  const list = perDay(recent, datesIn("30", today));
  const week = total(list.slice(-7));
  let streak = 0;
  const worked = new Set(entries.filter((e) => e.counted_s > 0).map((e) => e.date));
  for (const date of datesIn("365", today).reverse()) {
    if (!worked.has(date)) break;
    streak++;
  }
  return {
    generated_at: Math.floor(Date.now() / 1000),
    today: list[list.length - 1],
    week,
    all_time_counted_s: total(entries).counted_s,
    streak_days: streak,
    days: list,
    projects: totalsBy(recent, "project").map((t) => ({ name: t.name, seconds: t.counted_s, agent_s: t.agent_s })),
    classes: totalsBy(recent, "kind").filter((t) => t.counted_s > 0).map((t) => ({ id: t.name as ClassId, seconds: t.counted_s })),
    languages: totalsBy(recent, "language").filter((t) => t.name && t.counted_s > 0).map((t) => ({ name: t.name, seconds: t.counted_s })),
    history: entries,
    today_spans: COUNTED,
    today_detail: { you: YOU, agent: AGENT, projects: todayProjects() },
    devices: [
      { id: 1, name: "Sample laptop", os: "windows", version: "0.1.19", online: true, last_seen_s_ago: 40, events: 18432, focus_backend: "GetForegroundWindow", idle_backend: "GetLastInputInfo" },
      { id: 2, name: "Sample desktop", os: "linux", version: "", online: false, last_seen_s_ago: 3 * 3600, events: 912, focus_backend: "none", idle_backend: null },
    ],
  };
}

export function sampleProject(name: string): Project {
  const list = days(0.55);
  const total = sum(list, "counted_s");
  const week = list.slice(-7);
  const now = Math.floor(Date.now() / 1000);
  return {
    name: name || "sample/game-port",
    ...sampleLabels(name || "sample/game-port"),
    repo_url: null,
    hidden: false,
    first_seen: now - 60 * 86400,
    last_seen: now - 1800,
    total_counted_s: total * 2,
    week_counted_s: sum(week, "counted_s"),
    week_agent_s: sum(week, "agent_s"),
    commit_count: 41,
    days: list,
    classes: classes(total),
    languages: [
      { name: "Rust", seconds: Math.round(total * 0.74) },
      { name: "TOML", seconds: Math.round(total * 0.06) },
    ],
    commits: [
      { short: "a1b2c3d", url: null, at: now - 3600, files: 4, added: 212, removed: 38 },
      { short: "9f8e7d6", url: null, at: now - 2 * 86400, files: 1, added: 14, removed: 2 },
    ],
  };
}

export function sampleCommits(): ProjectCommits {
  const now = Math.floor(Date.now() / 1000);
  const rows: [string, number, number, number, number, number][] = [
    ["a1b2c3d4e5", 1, 4, 212, 38, 96], ["9f8e7d6c5b", 47, 1, 14, 2, 22], ["4c5d6e7f80", 52, 7, 340, 120, 185],
    ["11aa22bb33", 75, 2, 40, 9, 41], ["77cc88dd99", 98, 3, 91, 60, 73],
  ];
  return {
    name: GAME,
    commits: rows.map(([sha, hours, files, added, removed, minutes]) => ({ sha, at: now - hours * H, files, added, removed, counted_s: minutes * 60 })),
    since_last_commit_s: 25 * 60,
    more: false,
  };
}

export function sampleBranches(): ProjectBranches {
  const today = iso(new Date());
  const [main, feature, none] = [9.5 * H, 4.2 * H, 15.1 * H];
  return { from: shiftDays(today, -29), to: today, counted_s: main + feature + none, branches: [{ branch: "main", counted_s: main }, { branch: "save-states", counted_s: feature }], other_branches_s: 0, no_branch_s: none };
}

/** Made-up prompt counts in the contract's shape. The range is the one asked for; a project scales the counts down. */
export function samplePrompts(from: string, to: string, project: string | null): Prompts {
  const dates = datesIn("custom", iso(new Date()), from || undefined, to || undefined);
  const scale = project ? 0.6 : 1;
  const per_day = dates.map((date, i) => ({ date, prompts: i % 6 === 5 ? 0 : Math.round((8 + ((i * 7) % 13)) * scale) }));
  const all = per_day.reduce((sum, d) => sum + d.prompts, 0);
  const tools = [
    { id: "claude-code", name: "Claude Code", share: 0.55 },
    { id: "codex", name: "Codex", share: 0.3 },
    { id: "cursor", name: "Cursor", share: 0.15 },
  ];
  return {
    generated_at: Math.floor(Date.now() / 1000),
    from: dates[0] ?? from,
    to: dates[dates.length - 1] ?? to,
    project,
    reported: true,
    total_prompts: all,
    avg_words: 14.6,
    per_tool: tools.map((t) => ({ id: t.id, name: t.name, prompts: Math.round(all * t.share) })),
    per_day,
  };
}

/** `?demo=1` shows a day with window kinds; `?demo=unknown` a day nothing is known about, `?demo=never` no setting. */
export function sampleWindows(variant: string | null): WindowDays {
  const day = { from: "2026-12-28", to: "2026-12-28", ever: variant !== "never" && variant !== "empty", counted_s: 14_400, known_s: 9_300 };
  if (variant === "never" || variant === "empty" || variant === "unknown") return { ...day, known_s: 0, hint: [], labels: [] };
  return {
    ...day,
    hint: [{ id: "video", seconds: 540 }, { id: "chat", seconds: 180 }],
    labels: [{ id: "debugging", seconds: 3_900 }, { id: "code_review", seconds: 2_400 }, { id: "planning", seconds: 1_500 }],
  };
}

const shiftDays = (date: string, days: number) => {
  const d = fromIso(date);
  d.setDate(d.getDate() + days);
  return iso(d);
};

/** A made-up day for the day page. `?demo=empty` shows a day with nothing in it. */
export function sampleDay(params: URLSearchParams): ReplayDay {
  const today = iso(new Date());
  const date = params.get("date") || today;
  const start = fromIso(date).getTime() / 1000;
  const day = { date, today, timezone: Intl.DateTimeFormat().resolvedOptions().timeZone, day_start_ts: start, day_end_ts: fromIso(shiftDays(date, 1)).getTime() / 1000 };
  if (params.get("demo") === "empty") return { ...day, stored_s: 0, computers: [], spans: [], languages: [], tools: [] };
  const span = (from_h: number, to_h: number, project: string, kind: string, computer = 0) => ({ start_s: from_h * H, end_s: to_h * H, project, kind, computer });
  const spans = [
    span(8.1, 8.25, GAME, "typing"), span(8.25, 8.55, GAME, "reading"), span(8.56, 9.4, GAME, "editing"), span(9.4, 9.6, GAME, "terminal"),
    span(10.2, 11.5, GAME, "editing"), span(11.55, 11.9, "", "terminal"),
    span(14, 14.3, SITE, "testing", 1), span(14.3, 15.1, SITE, "editing", 1), span(16.5, 17.9, SITE, "terminal", 1),
  ];
  return {
    ...day,
    stored_s: lengthSeconds(spans.map((s) => period(s.start_s / H, s.end_s / H))),
    computers: ["Sample laptop", "Sample desktop"],
    spans,
    languages: spans.filter((s) => s.kind === "editing" || s.kind === "testing").map((s) => ({ start_s: s.start_s, end_s: s.end_s, language: s.project === GAME ? "Rust" : "TypeScript" })),
    tools: [{ project: GAME, name: "Claude Code", prompts: 14 }, { project: SITE, name: "Codex", prompts: 6 }],
  };
}

/** A made-up week. `?demo=empty` is an account with nothing counted, `?demo=first` one in its first week. */
export function sampleWeek(params: URLSearchParams): Week {
  const variant = params.get("demo");
  const today = iso(new Date());
  const monday = (date: string) => shiftDays(date, -((fromIso(date).getDay() + 6) % 7));
  const from = monday(params.get("week") || today);
  const running = from === monday(today);
  const first_day = variant === "empty" ? null : variant === "first" ? monday(today) : shiftDays(monday(today), -5 * 7);
  const compared_days = running ? ((fromIso(today).getDay() + 6) % 7) + 1 : 7;
  const hours = [3.2, 4.6, 0, 2.8, 5.1, 1.4, 0];
  const days = hours.map((h, i) => {
    const date = shiftDays(from, i);
    const seconds = first_day && date >= first_day && date <= today ? h * H : 0;
    return { date, counted_s: seconds, kinds: classes(seconds).map((c) => ({ kind: c.id, seconds: c.seconds })) };
  });
  const sum = (counted: { date: string; counted_s: number }[]) => {
    const worked = counted.filter((d) => d.counted_s > 0);
    const best = worked.reduce<(typeof worked)[number] | null>((most, d) => (!most || d.counted_s > most.counted_s ? d : most), null);
    const all = worked.reduce((a, d) => a + d.counted_s, 0);
    return { counted_s: all, days_worked: worked.length, best: best && { date: best.date, counted_s: best.counted_s }, top: all ? { project: GAME, counted_s: Math.round(all * 0.6) } : null };
  };
  const total = sum(days.slice(0, compared_days));
  const before = shiftDays(from, -7);
  const previous = first_day && first_day <= shiftDays(before, compared_days - 1)
    ? sum(Array.from({ length: compared_days }, (_, i) => ({ date: shiftDays(before, i), counted_s: shiftDays(before, i) >= first_day ? [2.5, 3.9, 1.2, 3.4, 4, 0, 0.8][i] * H : 0 })))
    : null;
  return {
    from, to: shiftDays(from, 6), today, timezone: Intl.DateTimeFormat().resolvedOptions().timeZone, running, first_day, compared_days, days, total, previous,
    streak: total.counted_s ? 2 : 0,
    goals: variant === "empty" || variant === "first" ? [] : [
      { id: 1, period: "day", project: null, languages: [], days_off: [7], off_days: compared_days === 7 ? 1 : 0, target_s: 4 * H, made: null, done_s: total.counted_s, reached_days: days.slice(0, compared_days).filter((d) => d.counted_s >= 4 * H).length },
      { id: 2, period: "week", project: null, languages: [], days_off: [], off_days: 0, target_s: 20 * H, made: shiftDays(from, 1), done_s: total.counted_s, reached_days: 0 },
    ],
    later_goals: 0,
  };
}

/** `?demo=empty`: nothing reported yet. `?demo=off`: counting never turned on. */
export function sampleAiUsage(from: string, to: string): AiUsage {
  const variant = typeof window === "undefined" ? null : new URLSearchParams(window.location.search).get("demo");
  const today = iso(new Date());
  const empty = variant === "empty" || variant === "off";
  const tokens = (n: number): Tokens => ({ input: 9_000 * n, output: 24_000 * n, cache_write: 160_000 * n, cache_read: 2_900_000 * n, total: 3_093_000 * n });
  // `n` is a number of sample units; `unpriced` units are from a model with no price.
  const spend = (n: number, counted_s: number, unpriced = 0): Timed => {
    const cost_usd = n === 0 ? 0 : n === unpriced ? null : (n - unpriced) * 2.27;
    return { tokens: tokens(n), cost_usd, unpriced_tokens: tokens(unpriced).total, self_reported: false, counted_s, cost_per_counted_hour_usd: cost_usd && counted_s >= 60 ? cost_usd / (counted_s / H) : null };
  };
  const days = datesIn("custom", today, from, to).map((date, i) => {
    const n = empty ? 0 : (i * 5) % 7;
    return { date, ...spend(n, n * 0.6 * H, n === 6 ? 1 : 0) };
  });
  const n = days.reduce((sum, d) => sum + d.tokens.total / 3_093_000, 0);
  const hidden = days.reduce((sum, d) => sum + d.unpriced_tokens / 3_093_000, 0);
  const counted = days.reduce((sum, d) => sum + d.counted_s, 0);
  const row = (share: number, unpriced = 0) => spend(Math.round(n * share), 0, unpriced);
  return {
    from, to, today, timezone: "UTC",
    collecting: variant !== "off",
    has_data: !empty,
    estimate: "Costs are estimates at public API list prices, not what you paid.",
    plan_month_cents: empty ? null : 2000,
    totals: spend(n, counted, hidden),
    days,
    models: empty ? [] : [{ model: "claude-sonnet", ...row(0.7) }, { model: "gpt-codex", ...row(0.2) }, { model: "local-model", ...spend(Math.round(hidden), 0, Math.round(hidden)) }],
    tools: empty ? [] : [{ id: "claude-code", name: "Claude Code", ...row(0.75, hidden) }, { id: "codex", name: "Codex", ...row(0.25) }],
    projects: empty ? [] : [{ project: GAME, ...spend(Math.round(n * 0.65), counted * 0.6, hidden) }, { project: SITE, ...spend(Math.round(n * 0.35), counted * 0.4) }],
  };
}

/** `?demo=empty`: on no board yet. */
export function sampleBoards(): BoardList {
  const empty = typeof window !== "undefined" && new URLSearchParams(window.location.search).get("demo") === "empty";
  return {
    max_made: 10, max_joined: 30, max_members: 50,
    boards: empty ? [] : [
      { id: 1, name: "Sample club", owner: true, owner_username: "sample", members: 3 },
      { id: 2, name: "Sample game jam", owner: false, owner_username: "sample-river", members: 8 },
    ],
  };
}

export function sampleBoard(id: number): Board {
  const owner = id !== 2;
  const member = (username: string, display_name: string, today: number, me = false, made = false) =>
    ({ username, display_name, me, owner: made, today_s: today, week_s: today * 4 + 3600, month_s: today * 11 + 7200, streak_days: Math.round(today / H) * 2 });
  return {
    id, name: owner ? "Sample club" : "Sample game jam", owner, code: owner ? "sample-invite-code" : null, max_members: 50,
    members: [member("sample", "Sample Person", 9000, true, owner), member("sample-river", "Sample River", 12360, false, !owner), member("sample-jules", "Sample Jules", 0)],
  };
}

export const sampleInvite = (): Invite => ({
  name: "Sample club", owner: { username: "sample-river", display_name: "Sample River" }, members: 3, max_members: 50, full: false, joined: false, id: null,
});

const GOALS: (GoalScope & { id: number })[] = [
  { id: 1, period: "day", project: null, languages: [], days_off: [6, 7], target_s: 4 * H },
  { id: 2, period: "week", project: null, languages: [], days_off: [], target_s: 20 * H },
  { id: 3, period: "month", project: GAME, languages: ["Rust"], days_off: [], target_s: 40 * H },
];

export function sampleGoals(): GoalList {
  const done = [2.6, 14, 31];
  return {
    limit: 10,
    projects: [GAME, SITE],
    languages: ["Rust", "TypeScript"],
    goals: GOALS.map((goal, i) => ({ ...goal, done_s: done[i] * H, off_today: goal.days_off.includes(((new Date().getDay() + 6) % 7) + 1) })),
  };
}

export function sampleGoalHistory(): GoalHistory {
  const today = iso(new Date());
  const day = (back: number, off: number[], target_s: number): PastPeriod => {
    const from = shiftDays(today, -back);
    const done_s = ((back * 7) % 9) * 0.8 * H;
    const result = off.includes(((fromIso(from).getDay() + 6) % 7) + 1) ? "off" : done_s >= target_s ? "hit" : "miss";
    return { from, to: from, done_s, result };
  };
  return {
    goals: GOALS.map((goal) => {
      const count = goal.period === "day" ? 30 : goal.period === "week" ? 12 : 3;
      const step = goal.period === "day" ? 1 : goal.period === "week" ? 7 : 30;
      const periods = Array.from({ length: count }, (_, i): PastPeriod => {
        const back = (count - i) * step;
        if (goal.period === "day") return day(back, goal.days_off, goal.target_s);
        const done_s = goal.target_s * (0.5 + ((i * 5) % 8) / 10);
        const start = goal.period === "week" ? shiftDays(today, -back - ((fromIso(today).getDay() + 6) % 7)) : iso(new Date(fromIso(today).getFullYear(), fromIso(today).getMonth() - (count - i), 1));
        return { from: start, to: start, done_s, result: done_s >= goal.target_s ? "hit" : "miss" };
      });
      return { ...goal, periods };
    }),
  };
}

/** `?demo=empty`: nothing counted. */
export function sampleRecap(kind: "month" | "year", asked: string | null): Recap {
  const empty = typeof window !== "undefined" && new URLSearchParams(window.location.search).get("demo") === "empty";
  const today = iso(new Date());
  const from = kind === "year" ? `${asked ?? today.slice(0, 4)}-01-01` : `${asked ?? today.slice(0, 7)}-01`;
  const start = fromIso(from);
  const end = kind === "year" ? new Date(start.getFullYear(), 11, 31) : new Date(start.getFullYear(), start.getMonth() + 1, 0);
  const to = iso(end);
  const running = today <= to;
  const days: Recap["days"] = [];
  // Today is the day Today's sample shows, so the two agree.
  for (let d = from, i = 0; d <= (running ? today : to); d = shiftDays(d, 1), i++) {
    days.push({ date: d, counted_s: empty ? 0 : d === today ? lengthSeconds(COUNTED) : ((i * 7) % 11) * 0.4 * H });
  }
  const counted_s = days.reduce((a, d) => a + d.counted_s, 0);
  const worked = days.filter((d) => d.counted_s >= 60);
  const part = (share: number) => Math.round(counted_s * share);
  const month_seconds = kind === "year" ? Array.from({ length: 12 }, (_, m) => days.filter((d) => Number(d.date.slice(5, 7)) === m + 1).reduce((a, d) => a + d.counted_s, 0)) : null;
  return {
    kind, from, to, today, timezone: "UTC", running, days, counted_s, active_days: worked.length,
    best_day: worked.reduce<Recap["best_day"]>((best, d) => (!best || d.counted_s > best.counted_s ? d : best), null),
    longest_streak_days: counted_s ? Math.min(worked.length, 9) : 0,
    projects: counted_s ? [{ project: GAME, counted_s: part(0.55) }, { project: SITE, counted_s: part(0.3) }] : [],
    project_count: counted_s ? 2 : 0, new_projects: counted_s ? 1 : 0,
    languages: counted_s ? [{ name: "Rust", seconds: part(0.5) }, { name: "TypeScript", seconds: part(0.3) }] : [],
    kinds: classes(counted_s).map((c) => ({ kind: c.id, seconds: c.seconds })),
    ai_tools: counted_s ? [{ id: "claude-code", name: "Claude Code", prompts: 214 }, { id: "codex", name: "Codex", prompts: 63 }] : [],
    prompts: counted_s ? 277 : 0, commits: counted_s ? 41 : 0,
    weekday_seconds: [], hour_seconds: [], month_seconds,
    busiest_weekday: counted_s ? { weekday: 2, counted_s: part(0.2) } : null,
    busiest_hour: counted_s ? { hour: 16, counted_s: part(0.12) } : null,
    previous: counted_s ? { from: shiftDays(from, -days.length), to: shiftDays(from, -1), counted_s: part(0.85), active_days: Math.min(12, worked.length), change_s: part(0.15) } : null,
  };
}

export const sampleHiding = (): Hiding => ({
  profile: { hide_projects: false },
  projects: [{ id: GAME, hidden: false, merged: [] }, { id: SITE, hidden: true, merged: [] }],
});

export function sampleFocus(): Focus {
  const today = iso(new Date());
  const longest = [118, 96, 74, 51, 38].map((minutes, i) => ({ date: shiftDays(today, -(i * 5 + 2)), seconds: minutes * 60, project: i % 2 ? SITE : GAME }));
  return { longest, over_25_min: 23, average_over_25_min_s: 44 * 60 };
}

export function sampleLevels(): Levels {
  const today = iso(new Date());
  const level = (hours: number, back: number): Level => {
    const n = Math.floor(Math.sqrt(hours));
    return { level: n, counted_s: hours * H, level_from_s: n * n * H, next_level_s: (n + 1) * (n + 1) * H, reached_on: n ? shiftDays(today, -back) : null };
  };
  const marks: [Milestone["kind"], number, number][] = [
    ["hours", 1, 132], ["hours", 10, 132], ["hours", 50, 132], ["hours", 100, 132], ["hours", 250, 132], ["hours", 500, 132], ["hours", 1000, 132],
    ["streak", 7, 19], ["streak", 14, 19], ["streak", 30, 19], ["streak", 90, 19], ["streak", 365, 19],
    ["commit", 1, 1], ["projects", 5, 3], ["projects", 20, 3], ["languages", 5, 2],
  ];
  return {
    overall: level(132, 6),
    languages: [{ language: "Rust", ...level(70, 11) }, { language: "TypeScript", ...level(41, 30) }],
    milestones: marks.map(([kind, target, value], i) => ({ id: `${kind}-${target}`, kind, target, value, reached_on: value >= target ? shiftDays(today, -(90 - i * 4)) : null })),
  };
}

export const sampleLeaderboardLanguages = (): string[] => ["Rust", "TypeScript", "Go"];

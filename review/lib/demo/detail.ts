// The made-up evidence of one submission: times, commits, checks, pictures. Everything follows from its number.
import type * as T from "../types";
import { HOUR, type Program, type Sub } from "./data";

const DAY = 24 * HOUR;
const KINDS = ["editing", "editing", "terminal", "browser"];

export function countedSecs(s: Sub): number {
  return s.claimed + (s.id % 3) * 1800;
}

/** Five days of two or three stretches that add up to the counted time. */
export function stretches(s: Sub): T.Workspace["stretches"] {
  const first = Math.floor(s.submitted / DAY) * DAY - 6 * DAY;
  const plan = [2, 3, 2, 1, 2].flatMap((n, day) => Array.from({ length: n }, (_, i) => ({ day, i })));
  const weights = plan.map((_, i) => 2 + ((i * 7 + s.id) % 5));
  const total = weights.reduce((a, b) => a + b, 0);
  const counted = countedSecs(s);
  let used = 0;
  const free = [8 * HOUR, 8 * HOUR, 8 * HOUR, 8 * HOUR, 8 * HOUR];
  return plan.map(({ day, i }, at) => {
    const secs = at === plan.length - 1 ? counted - used : Math.floor((counted * weights[at]) / total / 60) * 60;
    used += secs;
    const start_ms = first + day * DAY + free[day];
    const end_ms = start_ms + secs * 1000;
    free[day] += secs * 1000 + HOUR / 2;
    return { start_ms, end_ms, kind: KINDS[(at + s.id + i) % KINDS.length], project: s.title.toLowerCase().replaceAll(" ", "-") };
  });
}

function summed(list: T.Workspace["stretches"]) {
  const total: Record<string, number> = {};
  for (const x of list) total[x.kind] = (total[x.kind] ?? 0) + (x.end_ms - x.start_ms) / 1000;
  return Object.entries(total).map(([kind, secs]) => ({ kind, secs }));
}

function checks(s: Sub, list: T.Workspace["stretches"]): T.Check[] {
  const day = (x: T.Workspace["stretches"][number]) => new Date(x.start_ms).toISOString().slice(0, 10);
  const all: T.Check[] = [
    {
      id: "regular_input", level: "notice", title: "Even input",
      explanation: "In one stretch the gaps between keys and mouse moves were nearly all the same length for an hour or more.",
      honest: "Holding a key in a game, or a drawing tool that sends a steady signal.",
      evidence: list.slice(1, 3).map((x) => ({ text: "Input every 2.0 seconds", day: day(x), start_ms: x.start_ms, end_ms: Math.min(x.end_ms, x.start_ms + HOUR + 600_000) })),
      more: 1,
    },
    {
      id: "little_output", level: "notice", title: "Little to show for the time",
      explanation: "Five hours or more for each commit or saved file.",
      honest: "Research, planning, or an editor without the add-on.",
      evidence: [{ text: "6 h 10 m with no commit and no save", day: day(list[5]), start_ms: list[5].start_ms, end_ms: list[6].end_ms }],
      more: 0,
    },
    {
      id: "repo_again", level: "info", title: "Same repository again",
      explanation: "This person sent this repository in before.", honest: "An update to a project.",
      evidence: [{ text: "Submission from last month, approved", day: null, start_ms: null, end_ms: null }], more: 0,
    },
  ];
  return [...all.slice(0, s.notices), ...(s.infos ? [all[2]] : [])];
}

const CLEAR = [
  ["commit_dates", "Commit dates"], ["shared_commits", "Commits in other accounts"], ["repo_fork", "Not a fork"],
  ["overlap", "One computer at a time"], ["long_day", "No day without a long break"], ["copied_record", "Record not copied"],
];

export function detail(p: Program, s: Sub) {
  const list = stretches(s);
  const days = [...Map.groupBy(list, (x) => new Date(x.start_ms).toISOString().slice(0, 10))].map(([day, of]) => ({
    day, secs: of.reduce((n, x) => n + (x.end_ms - x.start_ms) / 1000, 0), kinds: summed(of),
  }));
  const repo = `https://github.com/example/${s.title.toLowerCase().replaceAll(" ", "-")}`;
  const project = list[0].project;
  const commits = list.filter((_, i) => i % 3 !== 1).map((x, i) => ({
    sha: `${((s.id * 7919 + i * 104_729) % 0xfffffff).toString(16).padStart(7, "0")}c0ffee`, at_ms: x.start_ms + 25 * 60_000, project,
    files: 1 + ((s.id + i) % 7), added: i === 2 && s.notices ? 4210 : 40 + ((s.id * 13 + i * 97) % 380), removed: (i * 31) % 90, url: null,
    github: (i === 4 ? "differ" : i === 6 ? "missing" : "match") as "match" | "differ" | "missing",
  }));
  const pictured = s.notices > 0 || s.id === 120;
  const request = (id: number, why: string, x: T.Workspace["stretches"][number], status: string, count: number) => ({
    id, why, start_ms: x.start_ms, end_ms: x.start_ms + HOUR, status: s.proof[id]?.status ?? status, note: s.proof[id]?.note ?? null,
    covered_secs: 3300, pictures: Array.from({ length: count }, (_, i) => x.start_ms + i * 12 * 60_000),
  });
  const others = p.subs
    .filter((o) => o.id !== s.id && o.username === s.username)
    .slice(0, 3)
    .map((o, i) => ({ id: o.id, title: o.title, status: o.status, submitted_ms: o.submitted, approved_secs: o.approved, same_repo: i === 0 && s.infos > 0, username: o.username }));
  return {
    from: days[0].day, to: days[days.length - 1].day, start_ms: list[0].start_ms, end_ms: s.submitted,
    counted_now_secs: countedSecs(s), agent_secs: Math.floor(s.claimed / 6), input_secs: Math.floor(s.claimed * 0.8),
    kinds: summed(list), days, stretches: list, stretches_more: 0,
    commits: commits.reverse(), commits_more: 0,
    github: {
      state: "done" as const,
      repos: [{ url: repo, error: null, fork_of: null, created_ms: list[0].start_ms - 2 * DAY, readme: s.status !== "changes", matched: commits.length - 2, differ: 1, missing: 1, unseen: 0 }],
    },
    checks: checks(s, list),
    clear: CLEAR.map(([id, title]) => ({ id, title })),
    checked_ms: s.submitted,
    proof: { on: true, requests: pictured ? [request(1, "A random check", list[1], "sent", 4), request(2, "Even input", list[3], "ok", 3)] : [] },
    others,
    github_url: repo,
  };
}

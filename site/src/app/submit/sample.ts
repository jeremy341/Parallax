// Invented submissions and reviews for ?demo=1. Changes are kept only until the page is reloaded.
// Other values of `demo` open a state: empty, closed, loading, error.
import { Refused } from "./api";
import { daysBetween, reasonText, statusWord } from "./logic";
import { dayOf } from "./time";
import type { Check, Decision, Mine, Outcome, Preview, Queue, QueueRow, Reason, ReviewProgram, Show, SubmissionsHome, Workspace } from "./types";

const HOUR = 3_600_000;
const DAY = 24 * HOUR;
const now = Date.now();
const zone = "Europe/Berlin";
const midnight = (daysAgo: number) => Math.floor(now / DAY) * DAY - daysAgo * DAY;
const at = (daysAgo: number, hour: number) => midnight(daysAgo) + hour * HOUR;
const iso = (daysAgo: number) => dayOf(midnight(daysAgo) + 12 * HOUR, zone);

const programs = [
  { slug: "sample-summer", name: "Sample Summer Build", about: "Build something of your own. Hours earn sample prizes." },
  { slug: "sample-night", name: "Sample Night Jam", about: "Small games and tools made after school." },
];
const [summer, night] = programs.map(({ slug, name }) => ({ slug, name }));

// Start hour, length in hours and kind of each counted stretch, per day.
const DAYS: [number, number, string][][] = [
  [[13, 1.4, "editing"], [14.6, 0.5, "typing"], [15.3, 0.7, "reading"]],
  [[16, 1.1, "editing"], [17.3, 0.6, "terminal"], [19, 1.2, "editing"]],
  [[9, 2.6, "editing"], [12, 0.4, "bridge"], [13, 2.2, "editing"], [15.5, 1.3, "typing"], [17, 2.4, "editing"], [20, 1.9, "testing"]],
  [],
  [[15, 0.9, "editing"], [16.2, 0.5, "reading"]],
  [[14, 1.6, "editing"], [15.9, 0.8, "typing"], [18, 1.1, "terminal"]],
];

function counted() {
  const stretches = DAYS.flatMap((day, i) => day.map(([hour, hours, kind]) => ({
    start_ms: at(8 - i, hour), end_ms: at(8 - i, hour) + Math.round(hours * HOUR), kind, project: "sample-game",
  })));
  const total = (rows: typeof stretches) => Math.round(rows.reduce((sum, s) => sum + s.end_ms - s.start_ms, 0) / 1000);
  const kinds = (rows: typeof stretches) => [...new Set(rows.map((s) => s.kind))].map((kind) => ({ kind, secs: total(rows.filter((s) => s.kind === kind)) }));
  const days = DAYS.map((_, i) => {
    const rows = stretches.filter((s) => s.start_ms >= midnight(8 - i) && s.start_ms < midnight(7 - i));
    return { day: iso(8 - i), secs: total(rows), kinds: kinds(rows) };
  }).filter((d) => d.secs > 0);
  return { stretches, days, kinds: kinds(stretches), secs: total(stretches) };
}
const work = counted();

const longDay: Check = {
  id: "no_long_break", level: "notice", title: "A long day without a long break",
  explanation: "24 hours passed with no 3 hours in a row that were not counted.",
  honest: "Hackathons and deadline days look like this.",
  evidence: [{ text: "11 h 48 m counted between 09:00 and 22:00", day: iso(6), start_ms: at(6, 9), end_ms: at(6, 22) }], more: 0,
};
const dense: Check = {
  id: "dense_input", level: "notice", title: "Input in nearly every second",
  explanation: "Keyboard or mouse input was seen in at least 95 of every 100 seconds for 20 minutes or more.",
  honest: "Games, drawing and long typing do this.",
  evidence: [
    { text: "2 h 24 m with input in 98% of seconds", day: iso(6), start_ms: at(6, 17), end_ms: at(6, 19.4) },
    { text: "1 h 6 m with input in 96% of seconds", day: iso(7), start_ms: at(7, 16), end_ms: at(7, 17.1) },
  ], more: 1,
};
const bigCommit: Check = {
  id: "large_commit", level: "info", title: "One commit holds most of the added lines",
  explanation: "One commit added more than 3,000 lines, which is most of what was added in these dates.",
  honest: "Lock files, generated code and first commits are often this large.",
  evidence: [{ text: "Commit 9c41e7a added 4,812 of 6,230 lines", day: iso(6), start_ms: at(6, 17.5), end_ms: at(6, 17.5) }], more: 0,
};
const late: Check = {
  id: "late_upload", level: "info", title: "Some time reached the server days later",
  explanation: "Part of the record was uploaded more than 48 hours after it was made.",
  honest: "Travel and computers that stay offline do this.",
  evidence: [{ text: "3 h 10 m uploaded three days after it happened", day: iso(3), start_ms: null, end_ms: null }], more: 0,
};
const clear = [
  ["regular_input", "No input at an even beat"], ["regular_prompts", "No prompts at an even beat"], ["overlap", "No time on two computers at once"],
  ["copied_record", "Not the same record as another account"], ["shared_commits", "No commits shared with another account"],
  ["repo_fork", "The repository is not a fork"], ["time_changed", "Counted time has not changed since it was sent"],
].map(([id, title]) => ({ id, title }));

const reason = (code: string, text: string): Reason => ({ code, text });

const someone = (username: string, name: string): Workspace["person"] => ({ username, name, trust: "unscored", timezone: zone, joined_ms: now - 90 * DAY, computers: 1, site_reviewer_link: false });

function workspace(id: number, over: Partial<Workspace>): Workspace {
  const claimed = over.claimed_secs ?? work.secs - 2 * 3600;
  return {
    id, program: summer, title: "Lantern, a puzzle game about light", status: "waiting", claimed_secs: claimed, approved_secs: null,
    submitted_ms: now - 3 * DAY, updated_ms: now - 3 * DAY,
    description: "A small browser game: turn mirrors until every lantern is lit. 24 levels, a level editor and saved progress.\nI built the game logic myself and used an agent for the editor screen.",
    repo_url: "https://github.com/sample/lantern", demo_url: "https://example.com/lantern", projects: ["sample-game"],
    from: iso(8), to: iso(3), start_ms: midnight(8), end_ms: midnight(2), round: 1, version: 3,
    person: { username: "sample-river", name: "Sample River", trust: "unscored", timezone: zone, joined_ms: now - 210 * DAY, computers: 1, site_reviewer_link: false },
    claim: null, counted_secs: work.secs, counted_now_secs: work.secs, agent_secs: 3 * 3600 + 720, input_secs: Math.round(work.secs * 0.81),
    kinds: work.kinds, days: work.days, stretches: work.stretches, stretches_more: 0,
    commits: [
      { sha: "e07b2d9c5a1f", at_ms: at(3, 16.6), project: "sample-game", files: 3, added: 96, removed: 14, url: "https://github.com/sample/lantern/commit/e07b2d9", github: "match" },
      { sha: "9c41e7a0b3d2", at_ms: at(6, 17.5), project: "sample-game", files: 41, added: 4812, removed: 6, url: "https://github.com/sample/lantern/commit/9c41e7a", github: "match" },
      { sha: "51aa0c8e77f4", at_ms: at(7, 18), project: "sample-game", files: 6, added: 420, removed: 88, url: "https://github.com/sample/lantern/commit/51aa0c8", github: "differ" },
      { sha: "0d3f9b12c6aa", at_ms: at(8, 15), project: "sample-game", files: 9, added: 902, removed: 0, url: null, github: "missing" },
    ],
    commits_more: 0,
    github: { state: "done", repos: [{ url: "https://github.com/sample/lantern", error: null, fork_of: null, created_ms: now - 40 * DAY, readme: true, matched: 2, differ: 1, missing: 1, unseen: 2 }] },
    checks: [longDay, dense, bigCommit, late], clear, checked_ms: now - 3 * DAY + HOUR,
    proof: { on: true, requests: [
      { id: 31, why: "Input in nearly every second", start_ms: at(6, 17.2), end_ms: at(6, 17.7), status: "sent", note: null, covered_secs: 1500, pictures: [at(6, 17.2), at(6, 17.3), at(6, 17.4), at(6, 17.55)] },
      { id: 32, why: "Picked at random", start_ms: at(3, 15), end_ms: at(3, 15.5), status: "ok", note: "The level editor, as described.", covered_secs: 1620, pictures: [at(3, 15.1), at(3, 15.3)] },
    ] },
    others: [
      { id: 88, program: night, title: "Lantern, first prototype", status: "approved", submitted_ms: now - 46 * DAY, approved_secs: 6 * 3600, same_repo: true, username: "sample-river" },
    ],
    notes: [{ at_ms: now - 2 * DAY, by: "sample-jules", text: "Demo loads. Level 7 is a nice one." }],
    history: [
      { at_ms: now - 3 * DAY, by: "sample-river", text: "Sent for review", detail: "Claimed all counted time" },
      { at_ms: now - 3 * DAY + HOUR, by: "Server", text: "Checks ran", detail: "2 to look at, 2 notes" },
    ],
    decision: null, held: null, appeal: null, second_look: false,
    can: { claim: true, decide: false, second: false, reopen: false },
    ...over,
  };
}

const mineClaim = () => ({ by: "sample", mine: true, until_ms: Date.now() + 30 * 60_000 });
const decided = (outcome: Outcome, over: Partial<Decision>): Decision => ({
  at_ms: now - DAY, outcome, approved_secs: null, reasons: [], message: "", cuts: [], checks: [], ...over,
});

const cut = { start_ms: at(6, 17), end_ms: at(6, 19.4), reason: "time_not_shown", text: "Some time is not shown by the record" };

const reviews = new Map<number, Workspace>([
  workspace(101, { claim: mineClaim(), can: { claim: true, decide: true, second: false, reopen: false } }),
  workspace(102, {
    title: "Tidepool weather station", program: night, status: "second_look", second_look: true, submitted_ms: now - 4 * DAY,
    person: { username: "sample-ada", name: "Sample Ada", trust: "suspicious", timezone: zone, joined_ms: now - 20 * DAY, computers: 2, site_reviewer_link: false },
    held: { by: "sample-jules", at_ms: now - DAY, outcome: "rejected", approved_secs: null, reasons: [reason("not_own_work", "Not the person's own work")], message: "Most of the commits in these dates were not seen on your computers, so we cannot count this as your work.", cuts: [], checks: [bigCommit], note: "Please check the commit history before agreeing." },
    claim: mineClaim(), can: { claim: true, decide: false, second: true, reopen: false },
  }),
  workspace(103, {
    person: someone("sample-noor", "Sample Noor"),
    title: "Pocket recipe box", status: "rejected", submitted_ms: now - 12 * DAY,
    appeal: { at_ms: now - 2 * DAY, text: "The long day was the school hackathon. I added the organiser's schedule to the README." },
    decision: decided("rejected", { at_ms: now - 6 * DAY, reasons: [reason("time_not_shown", "Some time is not shown by the record")], message: "We could not see the work behind the longest day.", checks: [longDay] }),
    claim: mineClaim(), can: { claim: true, decide: true, second: false, reopen: false },
  }),
  workspace(104, {
    title: "Bus times for my town", program: night, person: someone("sample-kai", "Sample Kai"), submitted_ms: now - 2 * DAY, checks: [late], clear,
    claim: { by: "sample-jules", mine: false, until_ms: now + 18 * 60_000 }, proof: { on: false, requests: [] }, others: [], notes: [],
    can: { claim: true, decide: false, second: false, reopen: false },
  }),
  workspace(105, {
    title: "Chiptune sketchpad", person: someone("sample-mo", "Sample Mo"), status: "approved", approved_secs: work.secs - 8640, submitted_ms: now - 9 * DAY,
    decision: decided("approved", { approved_secs: work.secs - 8640, reasons: [reason("time_not_shown", "Some time is not shown by the record")], message: "Lovely synth. We left out one stretch where the record shows input but no work.", cuts: [cut], checks: [dense] }),
    can: { claim: false, decide: false, second: false, reopen: true },
  }),
  workspace(106, { title: "Habit garden", person: someone("sample-lin", "Sample Lin"), submitted_ms: now - DAY, claimed_secs: 9 * 3600, checks: [], clear: [...clear, { id: "dense_input", title: "No long stretches of unbroken input" }], commits: [], github: { state: "off", repos: [] }, proof: { on: false, requests: [] }, others: [], notes: [] }),
].map((w) => [w.id, w]));

function queueRow(w: Workspace): QueueRow {
  return {
    id: w.id, program: w.program, title: w.title, status: w.status, claimed_secs: w.claimed_secs, approved_secs: w.approved_secs,
    submitted_ms: w.submitted_ms, updated_ms: w.updated_ms, username: w.person.username, name: w.person.name, round: w.round,
    notices: w.checks.filter((c) => c.level === "notice").length, infos: w.checks.filter((c) => c.level === "info").length,
    claim: w.claim, appeal: w.appeal !== null,
  };
}

function inShow(row: QueueRow, show: Show) {
  if (show === "waiting") return row.status === "waiting";
  if (show === "second_look") return row.status === "second_look";
  if (show === "appeal") return row.appeal;
  if (show === "mine") return !!row.claim?.mine;
  return !row.appeal && ["approved", "rejected", "changes"].includes(row.status);
}

function queue(program: string, show: Show): Queue {
  const all = [...reviews.values()].map(queueRow).filter((r) => !program || r.program.slug === program).sort((a, b) => a.submitted_ms - b.submitted_ms);
  const count = (s: Show) => all.filter((r) => inShow(r, s)).length;
  const waiting = all.filter((r) => r.status === "waiting");
  return {
    programs: [summer, night], counts: { waiting: count("waiting"), second_look: count("second_look"), appeal: count("appeal"), mine: count("mine") },
    oldest_ms: waiting[0]?.submitted_ms ?? null, rows: all.filter((r) => inShow(r, show)),
  };
}

// The participant's side.
function mine(id: number, over: Partial<Mine>): Mine {
  return {
    id, program: summer, title: "Lantern, a puzzle game about light", status: "waiting", claimed_secs: work.secs, approved_secs: null,
    submitted_ms: now - 2 * DAY, updated_ms: now - 2 * DAY,
    description: "A small browser game: turn mirrors until every lantern is lit.", repo_url: "https://github.com/sample/lantern",
    demo_url: "https://example.com/lantern", projects: ["sample-game"], from: iso(8), to: iso(3), counted_secs: work.secs, round: 1,
    decision: null, appeal: null, can: { edit: false, withdraw: true, appeal: false }, appeal_until_ms: null,
    timeline: [{ at_ms: now - 2 * DAY, by: "you", text: "Sent for review" }, { at_ms: now - 2 * DAY + 60_000, by: "server", text: "Checks ran" }],
    ...over,
  };
}
const answered = (text: string) => [
  { at_ms: now - 6 * DAY, by: "you" as const, text: "Sent for review" }, { at_ms: now - DAY, by: "reviewer" as const, text },
];

const submissions = new Map<number, Mine>([
  mine(201, {}),
  mine(202, {
    title: "Pocket recipe box", status: "changes", claimed_secs: 7 * 3600, counted_secs: 7 * 3600 + 900, submitted_ms: now - 6 * DAY, updated_ms: now - DAY,
    decision: decided("changes", { reasons: [reason("demo_missing", "The demo is missing or does not work")], message: "The demo link shows an empty page for us. Could you publish it again and send this back?" }),
    can: { edit: true, withdraw: true, appeal: false }, timeline: answered("Changes asked"),
  }),
  mine(203, {
    title: "Chiptune sketchpad", program: night, status: "approved", approved_secs: work.secs - 8640, submitted_ms: now - 9 * DAY, updated_ms: now - DAY,
    decision: decided("approved", { approved_secs: work.secs - 8640, reasons: [reason("time_not_shown", "Some time is not shown by the record")], message: "Lovely synth. We left out one stretch where the record shows input but no work.", cuts: [cut], checks: [dense] }),
    can: { edit: false, withdraw: false, appeal: true }, appeal_until_ms: now + 29 * DAY, timeline: answered("Approved with fewer hours"),
  }),
  mine(204, {
    title: "Habit garden", status: "rejected", claimed_secs: 9 * 3600, submitted_ms: now - 15 * DAY, updated_ms: now - 4 * DAY,
    decision: decided("rejected", { at_ms: now - 4 * DAY, reasons: [reason("outside_rules", "Outside the program's rules")], message: "This program is for projects started this summer. This one was made before that." }),
    can: { edit: false, withdraw: false, appeal: true }, appeal_until_ms: now + 26 * DAY, timeline: answered("Not accepted"),
  }),
  mine(205, { title: "Tidepool weather station", program: night, status: "second_look", claimed_secs: 5 * 3600 + 1800, submitted_ms: now - 4 * DAY, updated_ms: now - DAY }),
].map((s) => [s.id, s]));

const projects = [
  { id: "sample-game", last_ms: now - 3 * DAY, repo_url: "https://github.com/sample/lantern" },
  { id: "sample-synth", last_ms: now - 9 * DAY, repo_url: null },
  { id: "sample-website", last_ms: now - 20 * DAY, repo_url: null },
];

const row = ({ id, program, title, status, claimed_secs, approved_secs, submitted_ms, updated_ms }: Mine) =>
  ({ id, program, title, status, claimed_secs, approved_secs, submitted_ms, updated_ms });

function home(variant: string): SubmissionsHome {
  if (variant === "closed") return { enabled: false, programs: [], projects, submissions: [] };
  const list = variant === "empty" ? [] : [...submissions.values()].sort((a, b) => b.updated_ms - a.updated_ms).map(row);
  return { enabled: true, programs, projects, submissions: list };
}

function preview(query: URLSearchParams): Preview {
  const from = query.get("from") ?? "", to = query.get("to") ?? "";
  const chosen = query.getAll("projects").length;
  const all = daysBetween(from, to).map((day) => ({ day, secs: work.days.find((d) => d.day === day)?.secs ?? 0 }));
  const days = chosen ? all : [];
  const total = days.reduce((sum, d) => sum + d.secs, 0);
  const used = query.get("id") ? 0 : Math.min(total, 5400);
  return { counted_secs: total, used_secs: used, available_secs: total - used, days };
}

const adminPrograms: ReviewProgram[] = programs.map((p, i) => ({ ...p, open: i === 0, second_look: i === 0, reviewers: i === 0 ? ["sample-jules", "sample-river"] : [] }));

let nextId = 300;

function fail(status: number, message: string, by: string | null = null): never {
  throw new Refused(status, message, by);
}

export function demoRequest(method: "GET" | "POST", path: string, body: any): unknown {
  const url = new URL(path, "http://parallax.local");
  const variant = new URLSearchParams(window.location.search).get("demo") ?? "1";
  if (method === "GET" && variant === "loading") return new Promise(() => {});
  if (method === "GET" && variant === "error") fail(500, "The server is temporarily unavailable.");
  const parts = url.pathname.split("/").slice(3);

  if (parts[0] === "submissions") {
    if (parts.length === 1) {
      if (method === "GET") return home(variant);
      const id = nextId++;
      submissions.set(id, mine(id, { ...body, program: body.program === night.slug ? night : summer, counted_secs: body.claimed_secs, submitted_ms: Date.now(), updated_ms: Date.now(), status: "waiting" }));
      return { id };
    }
    if (parts[1] === "preview") return preview(url.searchParams);
    const sub = submissions.get(Number(parts[1])) ?? fail(404, "No such submission.");
    if (method === "GET") return sub;
    const event = (text: string) => ({ updated_ms: Date.now(), timeline: [...sub.timeline, { at_ms: Date.now(), by: "you" as const, text }] });
    if (parts[2] === "withdraw") Object.assign(sub, event("Withdrawn"), { status: "withdrawn", can: { edit: false, withdraw: false, appeal: false } });
    if (parts[2] === "appeal") Object.assign(sub, event("Appeal sent"), { appeal: { at_ms: Date.now(), text: body.text, answered_ms: null }, can: { edit: false, withdraw: false, appeal: false } });
    if (parts[2] === "resubmit") {
      const { csrf: _csrf, agree: _agree, ...fields } = body;
      Object.assign(sub, fields, event("Sent again"), { status: "waiting", round: sub.round + 1, decision: null, can: { edit: false, withdraw: true, appeal: false } });
    }
    return {};
  }

  // parts[0] is "review"
  if (parts[1] === "queue") {
    if (variant === "empty") return { programs: [summer, night], counts: { waiting: 0, second_look: 0, appeal: 0, mine: 0 }, oldest_ms: null, rows: [] } satisfies Queue;
    return queue(url.searchParams.get("program") ?? "", (url.searchParams.get("show") || "waiting") as Show);
  }
  if (parts[1] === "next") {
    const free = variant === "empty" ? undefined : queue(body.program ?? "", body.show ?? "waiting").rows.find((r) => !r.claim);
    if (!free) return { id: null };
    const w = reviews.get(free.id)!;
    Object.assign(w, { claim: mineClaim(), can: { ...w.can, decide: w.status === "waiting", second: w.status === "second_look" } });
    return { id: free.id };
  }
  if (parts[1] === "programs") {
    if (method === "GET") return { programs: adminPrograms };
    const program = adminPrograms.find((p) => p.slug === parts[2]) ?? fail(404, "No such program.");
    if (parts[3] === "reviewers") {
      program.reviewers = program.reviewers.filter((r) => r !== body.username);
      if (body.add) program.reviewers.push(body.username);
    } else Object.assign(program, { open: body.open, second_look: body.second_look, about: body.about });
    return {};
  }
  const w = reviews.get(Number(parts[2])) ?? fail(404, "No such submission.");
  if (method === "GET") return structuredClone(w);
  const note = (text: string, detail: string | null = null) => w.history.push({ at_ms: Date.now(), by: "sample", text, detail });
  const bump = () => { w.version++; w.updated_ms = Date.now(); };
  const stale = () => { if (body.version !== w.version) fail(409, "This submission changed since you opened it."); };
  switch (parts[3]) {
    case "claim":
      if (w.claim && !w.claim.mine && !body.take_over) fail(409, "Someone else is reviewing this.", w.claim.by);
      w.claim = mineClaim();
      w.can = { ...w.can, decide: w.status === "waiting" || w.appeal !== null, second: w.status === "second_look" };
      break;
    case "release":
      w.claim = null;
      w.can = { ...w.can, decide: false };
      break;
    case "decision": {
      stale();
      const approved = body.outcome === "approved" ? body.approved_secs : null;
      const result = decided(body.outcome, { at_ms: Date.now(), approved_secs: approved, message: body.message, cuts: body.cuts, reasons: body.reasons.map((code: string) => reason(code, reasonText(code))), checks: w.checks.filter((c) => body.checks.includes(c.id)) });
      const hold = w.second_look || body.outcome === "rejected";
      if (hold && !w.appeal) Object.assign(w, { status: "second_look", second_look: true, held: { by: "sample", ...result, note: body.note }, can: { claim: false, decide: false, second: false, reopen: false } });
      else Object.assign(w, { status: body.outcome, approved_secs: approved, decision: result, appeal: null, can: { claim: false, decide: false, second: false, reopen: true } });
      w.claim = null;
      note(hold ? "Decision held for a second look" : statusWord(body.outcome), body.note || null);
      bump();
      break;
    }
    case "second": {
      stale();
      const held = w.held!;
      if (body.agree) Object.assign(w, { status: held.outcome, approved_secs: held.approved_secs, decision: held, held: null, can: { claim: false, decide: false, second: false, reopen: true } });
      else Object.assign(w, { status: "waiting", held: null, can: { claim: true, decide: false, second: false, reopen: false } });
      w.claim = null;
      note(body.agree ? "Second look agreed" : "Sent back", body.note || null);
      bump();
      break;
    }
    case "notes":
      w.notes.push({ at_ms: Date.now(), by: "sample", text: body.body });
      break;
    case "recheck":
      w.checked_ms = Date.now();
      break;
    case "reopen":
      Object.assign(w, { status: "waiting", decision: null, approved_secs: null, can: { claim: true, decide: false, second: false, reopen: false } });
      note("Opened again", body.reason);
      bump();
      break;
    case "proof": {
      const request = w.proof.requests.find((r) => r.id === Number(parts[4]));
      if (request) Object.assign(request, { status: body.decision, note: body.note || null });
      break;
    }
  }
  return {};
}



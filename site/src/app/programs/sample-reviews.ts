// Invented submissions for ?demo=1: one of every state the queue and the review screen have to show.
import { dayOf } from "./time";
import type { Check, Decision, Outcome, QueueRow, Reason, Workspace } from "./types";

const HOUR = 3_600_000;
export const DAY = 24 * HOUR;
export const now = Date.now();
const zone = "Europe/Berlin";
const midnight = (daysAgo: number) => Math.floor(now / DAY) * DAY - daysAgo * DAY;
const at = (daysAgo: number, hour: number) => midnight(daysAgo) + hour * HOUR;
const iso = (daysAgo: number) => dayOf(midnight(daysAgo) + 12 * HOUR, zone);

export const summer = { slug: "sample-summer", name: "Sample Summer Build" };
export const night = { slug: "sample-night", name: "Sample Night Jam" };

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
export const CHECKS = [longDay, dense, bigCommit, late];
// One entry a stretch, so each can be left out on its own.
const copied: Check = {
  id: "copied_record", level: "notice", title: "Same stretches as another account",
  explanation: "10 or more counted stretches start and end at the same millisecond as in another account.",
  honest: "One person with two accounts.",
  evidence: work.stretches.slice(0, 2).map((s, i) => ({ text: "Starts and ends at the same millisecond as in another account", day: iso(8 - i), start_ms: s.start_ms, end_ms: s.end_ms })), more: 8,
};
const clear = [
  ["regular_input", "No input at an even beat"], ["regular_prompts", "No prompts at an even beat"], ["overlap", "No time on two computers at once"],
  ["copied_record", "Not the same record as another account"], ["shared_commits", "No commits shared with another account"],
  ["repo_fork", "The repository is not a fork"], ["time_changed", "Counted time has not changed since it was sent"],
].map(([id, title]) => ({ id, title }));

export const reason = (code: string, text: string): Reason => ({ code, text });
export const mineClaim = () => ({ by: "sample", mine: true, until_ms: Date.now() + 30 * 60_000 });
export const decided = (outcome: Outcome, over: Partial<Decision>): Decision => ({
  at_ms: now - DAY, outcome, approved_secs: null, reasons: [], message: "", cuts: [], checks: [], ...over,
});

const person = (username: string, name: string, computers = 1): Workspace["person"] => ({ username, name, timezone: zone, joined_ms: now - 210 * DAY, computers });

const replies = [
  { name: "Demo does not load", text: "The demo link did not load for us. Could you publish it again and send this back?" },
  { name: "README", text: "Please add a short README that says what the project does and how to run it." },
];

function workspace(id: number, over: Partial<Workspace>): Workspace {
  const claimed = over.claimed_secs ?? work.secs - 2 * 3600;
  const who = over.person ?? person("sample-river", "Sample River");
  const checks = over.checks ?? CHECKS;
  return {
    id, external_id: `ship-${4000 + id}`, program: summer, title: "Lantern, a puzzle game about light", status: "waiting", claimed_secs: claimed, approved_secs: null,
    username: who.username, name: who.name, submitted_ms: now - 3 * DAY, updated_ms: now - 3 * DAY, round: 1, version: 3,
    notices: checks.filter((c) => c.level === "notice").length, infos: checks.filter((c) => c.level === "info").length, connected: true,
    description: "A small browser game: turn mirrors until every lantern is lit. 24 levels, a level editor and saved progress.\nI built the game logic myself and used an agent for the editor screen.",
    repo_url: "https://github.com/sample/lantern", demo_url: "https://example.com/lantern", projects: ["sample-game"],
    from: iso(8), to: iso(3), start_ms: midnight(8), end_ms: midnight(2),
    person: who,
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
    checks, clear, checked_ms: now - 3 * DAY + HOUR,
    proof: { on: true, requests: [
      { id: 31, why: "Input in nearly every second", start_ms: at(6, 17.2), end_ms: at(6, 17.7), status: "sent", note: null, covered_secs: 1500, pictures: [at(6, 17.2), at(6, 17.3), at(6, 17.4), at(6, 17.55)] },
      { id: 32, why: "Picked at random", start_ms: at(3, 15), end_ms: at(3, 15.5), status: "ok", note: "The level editor, as described.", covered_secs: 1620, pictures: [at(3, 15.1), at(3, 15.3)] },
    ] },
    others: [{ id: 108, title: "Lantern, first prototype", status: "approved", submitted_ms: now - 46 * DAY, approved_secs: 6 * 3600, same_repo: true, username: "sample-river" }],
    notes: [{ at_ms: now - 2 * DAY, by: "sample-jules", text: "Demo loads. Level 7 is a nice one." }],
    history: [
      { at_ms: now - 3 * DAY, by: "Program", text: "Sent for review", detail: null },
      { at_ms: now - 3 * DAY + HOUR, by: "Server", text: "Checks ran", detail: "2 to look at, 2 notes" },
    ],
    decision: null, held: null, appeal: null, second_look: true, replies,
    can: { claim: true, decide: false, second: false, reopen: false },
    ...over,
  };
}

const cut = { start_ms: at(6, 17), end_ms: at(6, 19.4), reason: "time_not_shown", text: "Some time is not shown by the record" };
const fewer = work.secs - 8640;
const finished = { claim: false, decide: false, second: false, reopen: true };
const plain = { proof: { on: false, requests: [] }, others: [], notes: [] };

export function sampleReviews(): Map<number, Workspace> {
  return new Map([
    workspace(101, {
      claim: mineClaim(), can: { claim: true, decide: true, second: false, reopen: false }, round: 2,
      earlier: { ...decided("changes", { at_ms: now - 9 * DAY, reasons: [reason("readme_missing", "The README is missing")], message: replies[1].text }), by: "sample-jules", round: 1 },
      sent_back: { at_ms: now - DAY, by: "sample-max", note: "The long day is explained in the README. Please read it before deciding." },
    }),
    workspace(102, {
      title: "Tidepool weather station", status: "second_look", submitted_ms: now - 4 * DAY, person: person("sample-ada", "Sample Ada", 2),
      held: { by: "sample-jules", ...decided("rejected", { reasons: [reason("not_own_work", "Not the person's own work")], message: "Most of the commits in these dates were not seen on your computers, so we cannot count this as your work.", checks: [bigCommit] }), note: "Please check the commit history before agreeing." },
      claim: mineClaim(), can: { claim: true, decide: false, second: true, reopen: false },
    }),
    workspace(103, {
      title: "Pocket recipe box", status: "rejected", submitted_ms: now - 12 * DAY, person: person("sample-noor", "Sample Noor"),
      appeal: { at_ms: now - 2 * DAY, text: "The long day was the school hackathon. I added the organiser's schedule to the README." },
      decision: decided("rejected", { at_ms: now - 6 * DAY, by: "sample-jules", reasons: [reason("time_not_shown", "Some time is not shown by the record")], message: "We could not see the work behind the longest day.", checks: [longDay] }),
      claim: null, can: { claim: true, decide: false, second: false, reopen: false },
    }),
    workspace(104, {
      title: "Bus times for my town", person: person("sample-kai", "Sample Kai"), submitted_ms: now - 2 * DAY, checks: [late], ...plain,
      claim: { by: "sample-jules", mine: false, until_ms: now + 18 * 60_000 },
    }),
    workspace(105, {
      title: "Chiptune sketchpad", person: person("sample-mo", "Sample Mo"), status: "approved", approved_secs: fewer, submitted_ms: now - 9 * DAY,
      decision: decided("approved", { by: "sample-jules", approved_secs: fewer, reasons: [reason("time_not_shown", "Some time is not shown by the record")], message: "Lovely synth. We left out one stretch where the record shows input but no work.", cuts: [cut], checks: [dense] }),
      can: finished,
    }),
    workspace(106, { title: "Habit garden", person: person("sample-lin", "Sample Lin"), submitted_ms: now - DAY, claimed_secs: 9 * 3600, checks: [copied], clear: clear.filter((c) => c.id !== "copied_record"), commits: [], github: { state: "off", repos: [] }, ...plain }),
    // The participant removed the program: what it sent and the figures stay, the evidence is closed.
    workspace(107, {
      title: "Paper plane simulator", submitted_ms: now - 5 * DAY, connected: false,
      person: { username: "sample-sol", name: "Sample Sol", timezone: null, joined_ms: null, computers: null },
      kinds: [], days: [], stretches: [], commits: [], github: { state: "done", repos: [] }, checks: [], clear: [], checked_ms: null, ...plain,
    }),
    workspace(108, {
      title: "Lantern, first prototype", status: "approved", approved_secs: 6 * 3600, claimed_secs: 6 * 3600, submitted_ms: now - 46 * DAY, checks: [], ...plain,
      decision: decided("approved", { by: "sample", at_ms: now - 44 * DAY, approved_secs: 6 * 3600 }), can: finished,
    }),
    workspace(109, {
      title: "Lunch queue counter", status: "changes", submitted_ms: now - 7 * DAY, person: person("sample-teo", "Sample Teo"), checks: [late], ...plain,
      decision: decided("changes", { by: "sample", reasons: [reason("demo_missing", "The demo is missing or does not work")], message: replies[0].text }), can: finished,
    }),
    workspace(201, {
      program: night, title: "Night sky quiz", person: person("sample-ivy", "Sample Ivy"), submitted_ms: now - 2 * DAY, checks: [late], second_look: false, replies: [], ...plain,
    }),
  ].map((w) => [w.id, w]));
}

export const row = (w: Workspace): QueueRow => ({
  id: w.id, external_id: w.external_id, title: w.title, username: w.username, name: w.name, status: w.status, claimed_secs: w.claimed_secs,
  counted_secs: w.counted_secs, approved_secs: w.approved_secs, submitted_ms: w.submitted_ms, updated_ms: w.updated_ms, round: w.round,
  notices: w.notices, infos: w.infos, claim: w.claim, appeal: w.appeal !== null, connected: w.connected,
});

// Made-up programs, people and submissions for demo mode. Nothing here is real.
import type * as T from "../types";

export const ME = { username: "sam", name: "Sam Rivera" };
export const HOUR = 3_600_000;
const DAY = 24 * HOUR;

export interface Member { username: string; name: string; role: T.Role; markers: T.Marker[]; since_ms: number }

export interface Sub {
  id: number;
  title: string;
  username: string;
  name: string;
  status: T.Status;
  claimed: number;
  approved: number | null;
  submitted: number;
  updated: number;
  round: number;
  notices: number;
  infos: number;
  version: number;
  claim: { by: string; until: number } | null;
  hold: { by: string; at_ms: number; reason: string } | null;
  asked: { by: string; at_ms: number; note: string } | null;
  scores: { score: number; note: string; by: string; at_ms: number; round: number }[];
  proposal: { message: string; note: string; days: number | null; by: string; at_ms: number } | null;
  banned: boolean;
  appeal: { at_ms: number; text: string } | null;
  /** Who confirmed the decision at a second look. */
  confirmed?: string;
  /** The last decision, or the first opinion while it waits for a second look. */
  decision: (T.Decision & { by: string }) | null;
  opened: T.Opened | null;
  notes: { at_ms: number; by: string; text: string }[];
  history: { at_ms: number; by: string; text: string; detail: string | null }[];
  proof: Record<number, { status: string; note: string | null }>;
  /** False once the participant removed the program. */
  connected: boolean;
  sent_back: T.Workspace["sent_back"];
  earlier: T.Workspace["earlier"];
}

export interface Program {
  slug: string;
  name: string;
  verified: boolean;
  members: Member[];
  subs: Sub[];
  invites: { id: number; code: string; role: T.Role; by: string; expires_ms: number }[];
  settings: T.SettingsForm;
  fields: T.Field[];
  replies: Record<string, T.Reply[]>;
  guidelines: { text: string; version: number; read: Record<string, number> };
  audit: T.AuditRow[];
  bans: T.Ban[];
  dev: T.Developers;
}

export interface State { programs: Program[]; next: number; signedIn: boolean }

const TITLES = [
  "Tide clock", "Pocket synth", "Bus stop board", "Moss garden sim", "Recipe scaler", "Star chart", "Paper plane lab",
  "Chess hints trainer", "Library shelf map", "Frog pond", "Morse pager", "Weather postcards", "Tiny ray tracer", "Bike route planner",
  "Flashcard press", "Sundial maker", "Lighthouse game", "Seed swap list", "Keyboard tester", "Ferry timetable",
  "Quilt designer", "Robot arm sketch", "Night sky radio", "Puzzle printer", "Soil sensor page", "Choir warmups",
  "Map of benches", "Type specimen tool", "Kite calculator", "Parcel tracker", "Terminal aquarium", "Zine layout helper",
  "Tram sound board", "Plant diary", "Dice for committees", "Glacier timeline", "Pixel loom", "Shared grocery list",
  "Orbit toy", "Door sign editor",
];
const PEOPLE = [
  ["ada", "Ada"], ["bo", "Bo Lindqvist"], ["cy", "Cy Okafor"], ["dee", "Dee Marsh"], ["eli", "Eli Brandt"],
  ["fern", "Fern Ito"], ["gus", "Gus Alvarez"], ["hal", "Hal Petrov"], ["ivy", "Ivy Chen"], ["jun", "Jun Sato"],
  ["kit", "Kit Moreau"], ["lux", "Lux Nair"], ["mo", "Mo Haddad"],
];

const reason = { approved: [], changes: [{ code: "readme_missing", text: "The README is missing" }], rejected: [{ code: "not_own_work", text: "Not their own work" }], ban: [{ code: "banned", text: "Banned from this program" }] };

export function decided(outcome: T.Outcome, secs: number | null, by: string, at: number, message: string, note = ""): T.Decision & { by: string } {
  return { at_ms: at, outcome, approved_secs: secs, reasons: reason[outcome], cuts: [], checks: [], message, note, by };
}

function submission(n: number, status: T.Status, now: number): Sub {
  const [username, name] = PEOPLE[n % PEOPLE.length];
  const claimed = (2 + ((n * 7) % 43)) * 3600 + ((n * 13) % 4) * 900;
  const submitted = now - (n * 5 + 3) * HOUR - (n % 7) * DAY;
  return {
    id: 100 + n, title: TITLES[n % TITLES.length], username, name, status, claimed, approved: null, submitted,
    updated: submitted + HOUR, round: n % 9 === 4 ? 2 : 1, notices: n % 6 === 1 ? 2 : n % 11 === 3 ? 1 : 0, infos: n % 4 === 2 ? 1 : 0,
    version: 1, claim: null, hold: null, asked: null, scores: [], proposal: null, banned: false, appeal: null, decision: null,
    opened: null, notes: [], history: [{ at_ms: submitted, by: username, text: "Sent in", detail: null }], proof: {},
    connected: true, sent_back: null, earlier: null,
  };
}

function subs(first: number, plan: T.Status[], now: number): Sub[] {
  return plan.map((status, i) => {
    const s = submission(first + i, status, now);
    const reviewer = i % 2 ? "kim" : "noor";
    const at = now - (i + 1) * 7 * HOUR;
    if (status === "approved") s.decision = decided("approved", (s.approved = s.claimed), reviewer, at, "");
    if (status === "changes") s.decision = decided("changes", null, reviewer, at, "Please add a README that says how to run it.");
    if (status === "rejected") s.decision = decided("rejected", 0, reviewer, at, "Most of this was copied from a tutorial.");
    if (status === "second_look") s.decision = decided("approved", s.claimed, reviewer, at, "", "Big one, please look too.");
    if (status === "ban_proposed") s.proposal = { message: "The recorded time was made by a script.", note: "Input every 2.0 s for hours.", days: 90, by: reviewer, at_ms: at };
    if (s.decision) s.updated = at;
    return s;
  });
}

const GUIDELINES = `# Before you review

Open the repository and the demo. **Read the README.**

- Ask when something is unclear.
- A check is a reason to look, never a verdict.
- Say why when you leave time out.`;

function program(slug: string, name: string, members: Member[], list: Sub[], now: number): Program {
  return {
    slug, name, verified: slug === "harbor-jam", members, subs: list, invites: [],
    settings: { name, about: "A made-up program for trying the desk.", second_look: true, second_look_hours: 40, second_look_one_in: 10, appeal_days: 30, checks_off: [], replies: [{ name: "Nice work", text: "Looks good, thank you." }, { name: "README", text: "Please add a README that says how to run it." }] },
    fields: [
      { id: "demo_works", label: "The demo works", help: "Open it and try one thing.", kind: "checkbox", options: [], required: true, archived: false },
      { id: "category", label: "Category", help: "", kind: "select", options: ["Web", "Hardware", "Game", "Other"], required: false, archived: false },
    ],
    replies: {},
    guidelines: { text: GUIDELINES, version: 1, read: { [ME.username]: 1 } },
    audit: [
      { at_ms: now - 2 * DAY, by: ME.username, text: "Changed a member's markers", detail: "noor: final reviewer" },
      { at_ms: now - 6 * DAY, by: "noor", text: "Put a submission on hold", detail: "Moss garden sim" },
      { at_ms: now - 19 * DAY, by: ME.username, text: "Made a program key", detail: "Website" },
      { at_ms: now - 30 * DAY, by: ME.username, text: "Made the program", detail: null },
    ],
    bans: [],
    dev: {
      client_id: slug, has_secret: true, addresses: ["https://example.test/callback"], connected: 24,
      form_url: "https://example.test/form?hours={hours}&review={review_url}", submit_url: `https://parallax.dino.icu/submit/${slug}`,
      keys: [{ prefix: "kp_demo01", name: "Website", created_ms: now - 20 * DAY, last_used_ms: now - HOUR }],
      webhooks: [{ id: 1, url: "https://example.test/hook", created_ms: now - 20 * DAY, off_reason: null, last_status: 200, last_attempt_ms: now - 2 * HOUR }],
      deliveries: [
        { id: 1, webhook_id: 1, event: "submission.decided", submission_id: 101, state: "sent", attempts: 1, last_status: 200, last_error: null, created_ms: now - 2 * HOUR },
        { id: 2, webhook_id: 1, event: "submission.second_look", submission_id: 120, state: "failed", attempts: 6, last_status: 500, last_error: "The receiver answered with an error.", created_ms: now - 3 * DAY },
      ],
    },
  };
}

export function seed(now = Date.now()): State {
  const member = (username: string, name: string, role: T.Role, markers: T.Marker[] = []): Member => ({ username, name, role, markers, since_ms: now - 40 * DAY });
  const harbor = subs(1, [
    ...Array<T.Status>(19).fill("waiting"), "second_look", "second_look", "second_look", "ban_proposed", "ban_proposed",
    "approved", "approved", "approved", "changes", "changes", "rejected", "rejected", "withdrawn",
  ], now);
  const night = subs(34, ["waiting", "waiting", "waiting", "second_look", "approved", "changes", "rejected"], now);

  const [, b, c, d, e] = harbor;
  b.claim = { by: "kim", until: now + 20 * 60_000 };
  c.claim = { by: ME.username, until: now + 25 * 60_000 };
  d.hold = { by: "noor", at_ms: now - 5 * HOUR, reason: "Waiting for the program to confirm the dates." };
  e.asked = { by: "kim", at_ms: now - 9 * HOUR, note: "The hours look very even." };
  harbor[7].scores = [{ score: 62, note: "Long even stretches at night.", by: "vic", at_ms: now - 3 * HOUR, round: 1 }];
  for (const s of [harbor[24], harbor[29]]) s.appeal = { at_ms: now - 26 * HOUR, text: "The time on the test machine is mine too. Please look again." };
  harbor[9].notes = [{ at_ms: now - 2 * HOUR, by: "kim", text: "Demo was down this morning, try again later." }];
  harbor[31].connected = false;
  // A second look with everything a first pass can carry.
  const held = harbor[19];
  held.decision = {
    ...held.decision!,
    reasons: [{ code: "other_work", text: "Some time was on other work" }],
    approved_secs: held.claimed - 2 * 3600,
    checks: [{ id: "little_output", title: "Little to show for the time", explanation: "", honest: "" }],
    message: "Nice project. Two hours were on a different one, so they are left out.",
    note: "Big one, please look too.",
    answers: [{ id: "demo_works", label: "The demo works", value: true }, { id: "category", label: "Category", value: "Game" }],
  };
  held.notices = 2;
  held.history.push({ at_ms: held.updated, by: "noor", text: "Gave a first opinion", detail: null });
  // Round 2, returned once by a second look.
  const again = harbor[12];
  again.round = 2;
  again.earlier = { ...decided("changes", null, "kim", now - 6 * DAY, "Please add a README that says how to run it."), round: 1 };
  again.sent_back = { at_ms: now - 4 * HOUR, by: "noor", note: "The demo link gave an error when I tried it. Look once more." };
  // An appeal against fewer hours.
  harbor[24].approved = harbor[24].claimed - 3 * 3600;
  harbor[24].decision = { ...harbor[24].decision!, approved_secs: harbor[24].approved, reasons: [{ code: "other_work", text: "Some time was on other work" }], message: "Three hours were on another project." };
  harbor[25].username = harbor[0].username;
  harbor[25].name = harbor[0].name;

  // A month of finished ones, so the record pages have something to show.
  const done: T.Status[] = ["approved", "approved", "changes", "approved", "rejected", "approved", "approved", "changes"];
  const past = subs(60, Array.from({ length: 34 }, (_, i) => done[i % done.length]), now);
  past.forEach((s, i) => {
    const at = now - (((i * 7) % 27) * DAY + (i % 5 + 1) * HOUR);
    s.decision = { ...s.decision!, at_ms: at };
    s.updated = at;
    s.submitted = at - (1 + (i % 3)) * DAY;
    s.history[0] = { ...s.history[0], at_ms: s.submitted };
    s.history.push({ at_ms: at, by: s.decision.by, text: "Decided", detail: null });
  });
  for (const [i, s] of [...harbor.filter((x) => x.decision), ...past].entries()) s.opened = { repo: i % 6 !== 5, demo: i % 3 !== 2, secs: 45 + ((i * 97) % 900) };

  const programs = [
    program("harbor-jam", "Harbor Jam", [
      member(ME.username, ME.name, "lead"),
      member("noor", "Noor Aziz", "reviewer", ["final"]),
      member("kim", "Kim Berg", "reviewer"),
      member("theo", "Theo Park", "reviewer", ["no_review"]),
      member("vic", "Vic Duarte", "fraud"),
    ], [...harbor, ...past], now),
    program("night-shift", "Night Shift Sprint", [
      member("noor", "Noor Aziz", "lead"),
      member(ME.username, ME.name, "reviewer"),
      member("kim", "Kim Berg", "reviewer", ["final"]),
    ], night, now),
  ];
  const ban = { message: "The recorded time was made by a script.", note: "Input every 2.0 s for hours.", proposed_by: "kim", submission_id: null };
  programs[0].bans.push(
    { ...ban, id: 1, username: "rex", confirmed_by: ME.username, at_ms: now - 12 * DAY, until_ms: now + 78 * DAY, lifted: null },
    { ...ban, id: 2, username: "vee", confirmed_by: "noor", at_ms: now - 80 * DAY, until_ms: null, message: "The same project was sent twice under two names.", note: "",
      lifted: { at_ms: now - 50 * DAY, by: ME.username, reason: "It was a shared project after all." } },
  );
  programs[0].invites.push({ id: 900, code: "demo-welcome", role: "reviewer", by: ME.username, expires_ms: now + 5 * DAY });
  return { programs, next: 1000, signedIn: true };
}

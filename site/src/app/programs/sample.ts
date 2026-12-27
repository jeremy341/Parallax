// Stands in for the server with ?demo=1. Changes are kept only until the page is reloaded.
// Other values of `demo` open a state: signed-out, none (no program yet), empty, loading, error, and taken (somebody
// else takes the submission over just before the decision is sent).
import { Refused } from "./api";
import { reasonText } from "./logic";
import { CHECKS, DAY, decided, mineClaim, night, now, reason, row, sampleReviews, summer } from "./sample-reviews";
import type { Developers, Home, Queue, QueueRow, Settings, Show, Team, Workspace } from "./types";

const reviews = sampleReviews();

const programs: Home["programs"] = [
  { ...summer, role: "lead", verified: true, waiting: 0 },
  { ...night, role: "reviewer", verified: false, waiting: 0 },
];

const settings: Settings = {
  ...summer, about: "Build something of your own. Hours earn sample prizes.", verified: true,
  second_look: true, second_look_hours: 40, second_look_one_in: 10, appeal_days: 30,
  checks: [
    ...CHECKS.map(({ id, title, explanation, level }) => ({ id, title, explanation, level, on: true })),
    { id: "repo_older", title: "The repository is much older than the work", explanation: "The repository was made more than 30 days before the first counted time.", level: "info", on: false },
  ],
  replies: reviews.get(101)!.replies.map((r) => ({ ...r })),
};

const team: Team = {
  members: [
    { username: "sample", name: "Sample Person", role: "lead", since_ms: now - 60 * DAY, you: true },
    { username: "sample-jules", name: "Sample Jules", role: "reviewer", since_ms: now - 40 * DAY, you: false },
  ],
  invites: [{ id: 7, role: "reviewer", by: "sample", expires_ms: now + 5 * DAY }],
  reviewed: [{ username: "sample", decided: 14, last_ms: now - DAY }, { username: "sample-jules", decided: 9, last_ms: now - DAY }, { username: "sample-max", decided: 3, last_ms: now - 30 * DAY }],
};

const developers: Developers = {
  client_id: summer.slug, has_secret: true, addresses: ["https://summer.example/parallax/callback", "http://localhost:3000/callback"], connected: 38,
  keys: [{ prefix: "kp_sample1", name: "Program server", created_ms: now - 50 * DAY, last_used_ms: now - 3_600_000 }],
  webhooks: [{ id: 3, url: "https://summer.example/parallax/webhook", created_ms: now - 50 * DAY, off_reason: null, last_status: 200, last_attempt_ms: now - DAY }],
  deliveries: [
    { id: 12, webhook_id: 3, event: "submission.decided", submission_id: 105, state: "sent", attempts: 1, last_status: 200, last_error: null, created_ms: now - DAY },
    { id: 11, webhook_id: 3, event: "submission.decided", submission_id: 109, state: "failed", attempts: 6, last_status: 500, last_error: "The address answered 500", created_ms: now - 6 * DAY },
  ],
};

const fail = (status: number, message: string, by: string | null = null): never => {
  throw new Refused(status, message, by);
};

const inShow = (r: QueueRow, show: Show) =>
  show === "waiting" ? r.status === "waiting" && !r.appeal
    : show === "second_look" ? r.status === "second_look"
    : show === "appeal" ? r.appeal
    : show === "mine" ? !!r.claim?.mine
    : !r.appeal && ["approved", "rejected", "changes", "withdrawn"].includes(r.status);

function queue(program: string, show: Show, q = ""): Queue {
  const all = [...reviews.values()].filter((w) => w.program.slug === program).map(row).sort((a, b) => a.submitted_ms - b.submitted_ms);
  const count = (s: Show) => all.filter((r) => inShow(r, s)).length;
  const needle = q.trim().toLowerCase();
  return {
    counts: { waiting: count("waiting"), second_look: count("second_look"), appeal: count("appeal"), mine: count("mine") },
    oldest_ms: all.find((r) => r.status === "waiting")?.submitted_ms ?? null,
    rows: all.filter((r) => inShow(r, show) && (!needle || [r.title, r.username, r.external_id].some((v) => v.toLowerCase().includes(needle)))),
  };
}

function home(variant: string): Home {
  return {
    user: { username: "sample", name: "Sample Person" }, csrf: "sample", can_create: true,
    programs: variant === "none" ? [] : programs.map((p) => ({ ...p, waiting: variant === "empty" ? 0 : queue(p.slug, "waiting").rows.length })),
  };
}

/** What may be done with a submission the sample user holds. */
function claim(w: Workspace) {
  w.claim = mineClaim();
  w.can = { ...w.can, decide: w.status === "waiting" || w.appeal !== null, second: w.status === "second_look" };
}

function submission(method: string, parts: string[], body: any): unknown {
  const w = reviews.get(Number(parts[0])) ?? fail(404, "No such submission.");
  if (method === "GET") return structuredClone(w);
  const note = (text: string, detail: string | null = null) => w.history.push({ at_ms: Date.now(), by: "sample", text, detail });
  const bump = () => { w.version++; w.updated_ms = Date.now(); };
  const stale = () => { if (body.version !== w.version) fail(409, "This submission changed since you opened it."); };
  const done = { claim: false, decide: false, second: false, reopen: true };
  switch (parts[1]) {
    case "claim":
      if (w.claim && !w.claim.mine && !body.take_over) fail(409, "Someone else is reviewing this.", w.claim.by);
      claim(w);
      return { claim: w.claim };
    case "release":
      w.claim = null;
      w.can = { ...w.can, decide: false, second: false };
      break;
    case "decision": {
      if (new URLSearchParams(window.location.search).get("demo") === "taken") {
        w.claim = { by: "sample-jules", mine: false, until_ms: Date.now() + 30 * 60_000 };
        w.can = { ...w.can, decide: false };
        fail(409, "Someone else is reviewing this.", "sample-jules");
      }
      stale();
      const approved = body.outcome === "approved" ? body.approved_secs : null;
      const result = decided(body.outcome, {
        at_ms: Date.now(), by: "sample", approved_secs: approved, message: body.message, cuts: body.cuts,
        reasons: body.reasons.map((code: string) => reason(code, reasonText(code))), checks: w.checks.filter((c) => body.checks.includes(c.id)),
      });
      const hold = w.second_look && !w.appeal && body.outcome === "rejected";
      if (hold) Object.assign(w, { status: "second_look", held: { ...result, by: "sample", note: body.note }, can: { claim: false, decide: false, second: false, reopen: false } });
      else Object.assign(w, { status: body.outcome, approved_secs: approved, decision: result, appeal: null, can: done });
      w.claim = null;
      note(hold ? "Decision held for a second look" : "Decided", body.note || null);
      bump();
      return { saved: true, status: w.status };
    }
    case "second": {
      stale();
      const held = w.held!;
      if (body.agree) Object.assign(w, { status: held.outcome, approved_secs: held.approved_secs, decision: held, held: null, can: done });
      else Object.assign(w, { status: "waiting", held: null, sent_back: { at_ms: Date.now(), by: "sample", note: body.note }, can: { claim: true, decide: false, second: false, reopen: false } });
      w.claim = null;
      note(body.agree ? "Second look agreed" : "Sent back", body.note || null);
      bump();
      return { saved: true, status: w.status };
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
      const request = w.proof.requests.find((r) => r.id === Number(parts[2]));
      if (request) Object.assign(request, { status: body.decision, note: body.note || null });
      break;
    }
  }
  return {};
}

const secret = (kind: string) => `${kind}_SAMPLE_not_a_real_secret`;

export function demoRequest(method: "GET" | "POST", path: string, body: any): unknown {
  const url = new URL(path, "http://parallax.local");
  const variant = new URLSearchParams(window.location.search).get("demo") ?? "1";
  if (method === "GET" && variant === "loading") return new Promise(() => {});
  if (method === "GET" && variant === "error") fail(500, "The server is temporarily unavailable.");
  if (variant === "signed-out") fail(401, "Sign in first.");
  const [first, ...rest] = url.pathname.split("/").slice(3);

  if (!first) {
    if (method === "GET") return home(variant);
    if (programs.some((p) => p.slug === body.slug)) fail(400, "That slug is taken.");
    programs.push({ slug: body.slug, name: body.name, role: "lead", verified: false, waiting: 0 });
    return { slug: body.slug };
  }
  if (first === "invites") {
    if (method === "POST") return { slug: night.slug };
    return { program: night, role: "reviewer", expires_ms: now + 6 * DAY, member: false };
  }
  const program = programs.find((p) => p.slug === first) ?? fail(404, "No such program.");
  const [section, ...more] = rest;
  if (section === "queue") {
    const empty = { counts: { waiting: 0, second_look: 0, appeal: 0, mine: 0 }, oldest_ms: null, rows: [] };
    return variant === "empty" ? empty : queue(first, (url.searchParams.get("show") || "waiting") as Show, url.searchParams.get("q") ?? "");
  }
  if (section === "next") {
    const free = variant === "empty" ? undefined : queue(first, body.show ?? "waiting").rows.find((r) => !r.claim);
    if (!free) return { id: null };
    claim(reviews.get(free.id)!);
    return { id: free.id };
  }
  if (section === "submissions") return submission(method, more, body);

  // The sample's other program has nothing of its own behind these pages.
  const own = first === summer.slug;
  if (section === "settings") {
    if (program.role !== "lead") fail(403, "Only leads can do this.");
    const value = own ? settings : { ...settings, slug: first, name: program.name, about: "", verified: false, replies: [] };
    if (method === "GET") return structuredClone(value);
    const { csrf: _csrf, checks_off, ...fields } = body;
    Object.assign(value, fields, { checks: value.checks.map((c) => ({ ...c, on: !checks_off.includes(c.id) })) });
    program.name = fields.name;
    return {};
  }
  if (section === "team") {
    const value = own ? team : { members: team.members.map((m) => ({ ...m, role: m.you ? program.role : "lead" })), invites: [], reviewed: [] };
    const [action] = more;
    if (method === "GET") return structuredClone(value);
    if (action === "invite") {
      value.invites.push({ id: Date.now(), role: body.role, by: "sample", expires_ms: Date.now() + 7 * DAY });
      return { url: `${window.location.origin}/programs/?invite=SAMPLE-invite-code` };
    }
    if (action === "uninvite") value.invites = value.invites.filter((i) => i.id !== body.id);
    const member = value.members.find((m) => m.username === body.username);
    if ((action === "role" && body.role !== "lead" || action === "remove") && member?.role === "lead" && value.members.filter((m) => m.role === "lead").length === 1) fail(409, "A program always keeps one lead.");
    if (action === "role" && member) member.role = body.role;
    if (action === "remove") {
      value.members = value.members.filter((m) => m.username !== body.username);
      if (member?.you) programs.splice(programs.indexOf(program), 1);
    }
    return {};
  }
  if (section === "developers") {
    if (program.role !== "lead") fail(403, "Only leads can do this.");
    const value: Developers = own ? developers : { client_id: first, has_secret: false, addresses: [], connected: 0, keys: [], webhooks: [], deliveries: [] };
    if (method === "GET") return structuredClone(value);
    switch (more.join("/")) {
      case "addresses": {
        // Every removed address had some of the connections.
        const disconnected = Math.min(value.connected, 12 * value.addresses.filter((a) => !body.addresses.includes(a)).length);
        value.addresses = body.addresses;
        value.connected -= disconnected;
        return { disconnected };
      }
      case "secret": value.has_secret = true; return { client_secret: secret("pls") };
      case "keys": {
        const prefix = `kp_sample${value.keys.length + 2}`;
        value.keys.push({ prefix, name: body.name, created_ms: Date.now(), last_used_ms: null });
        return { key: secret(prefix), prefix };
      }
      case "keys/revoke": value.keys = value.keys.filter((k) => k.prefix !== body.prefix); break;
      case "webhooks": {
        const id = Date.now();
        value.webhooks.push({ id, url: body.url, created_ms: id, off_reason: null, last_status: null, last_attempt_ms: null });
        return { id, secret: secret("whsec") };
      }
      case "webhooks/delete": value.webhooks = value.webhooks.filter((w) => w.id !== body.id); break;
      case "webhooks/test": value.deliveries.unshift({ id: Date.now(), webhook_id: body.id, event: "webhook.test", submission_id: null, state: "pending", attempts: 0, last_status: null, last_error: null, created_ms: Date.now() }); break;
      case "deliveries/resend": Object.assign(value.deliveries.find((d) => d.id === body.id) ?? {}, { state: "pending", last_error: null }); break;
    }
    return {};
  }
  return fail(404, "Nothing here.");
}

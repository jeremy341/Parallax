// Demo mode: the server's paths and shapes, answered from memory. Only lib/api.ts may import this.
import { ApiError, type Send } from "../api";
import type * as T from "../types";
import { decided, HOUR, ME, seed, type Member, type Program, type State, type Sub } from "./data";
import { countedSecs, detail } from "./detail";
import { mostSecs } from "../desk/hours";
import { NO_SECOND, NOBODY_UNINVOLVED, REASON_TEXT } from "../desk/rules";
import { cover } from "../roles";

const CSRF = "demo";
const CLAIM_MS = 30 * 60_000;

// Pages and actions can load this module twice, so the memory hangs off globalThis.
const store = globalThis as typeof globalThis & { reviewDemo?: State };
const state = () => (store.reviewDemo ??= seed());
export const resetDemo = () => void (store.reviewDemo = undefined);

type Body = Record<string, any>;

function fail(status: number, message: string, code: string | null = null): never {
  throw new ApiError(status, message, code);
}
function missing(): never {
  fail(404, "Not found.");
}

function youIn(p: Program): { member: Member; you: T.You } {
  const member = p.members.find((m) => m.username === ME.username) ?? missing();
  const lead = member.role === "lead";
  const review = member.role !== "fraud" && !member.markers.includes("no_review");
  const final = review && (lead || member.markers.includes("final"));
  const can = { review, final, fraud: lead || member.role === "fraud" || member.markers.includes("final"), lead };
  return { member, you: { ...ME, role: member.role, markers: member.markers, can } };
}

const visible = (p: Program) => p.subs.filter((s) => s.username !== ME.username);
const takers = (p: Program) => p.members.filter((m) => m.role !== "fraud" && !m.markers.includes("no_review"));
const amongFirst = (groups: Member[][]) => groups.find((g) => g.length)?.some((m) => m.username === ME.username) ?? false;

/** Who may answer when nobody else can: the rule in review-desk.md. */
function maySecond(p: Program, s: Sub) {
  const first = s.decision?.by;
  const all = takers(p);
  return amongFirst([all.filter((m) => m.username !== first && (m.role === "lead" || m.markers.includes("final"))), all.filter((m) => m.username === first), all]);
}
function mayAppeal(p: Program, s: Sub) {
  const all = takers(p);
  const part = [s.decision?.by, s.confirmed];
  return amongFirst([all.filter((m) => !part.includes(m.username)), all.filter((m) => m.username === s.confirmed), all.filter((m) => m.username === s.decision?.by), all]);
}
const claimOf = (s: Sub) => (s.claim && s.claim.until > Date.now() ? { by: s.claim.by, mine: s.claim.by === ME.username, until_ms: s.claim.until } : null);
const open = (s: Sub) => ["waiting", "second_look", "ban_proposed"].includes(s.status) || s.appeal !== null;

const LISTS: Record<T.Show, (s: Sub) => boolean> = {
  waiting: (s) => s.status === "waiting",
  second_look: (s) => s.status === "second_look",
  ban_proposed: (s) => s.status === "ban_proposed",
  appeal: (s) => s.appeal !== null,
  mine: (s) => claimOf(s)?.mine === true,
  fraud: (s) => open(s) && (s.notices > 0 || s.asked !== null || s.scores.length > 0),
  done: (s) => ["approved", "rejected", "changes", "withdrawn"].includes(s.status) && !s.appeal,
};

function mayList(you: T.You, show: T.Show) {
  if (show === "fraud") return you.can.fraud;
  if (show === "second_look") return you.can.final;
  if (show === "ban_proposed") return you.can.lead;
  return you.role !== "fraud";
}

function counts(p: Program, you: T.You): T.Counts {
  const n = (show: T.Show) => (mayList(you, show) ? visible(p).filter(LISTS[show]).length : null);
  // The fraud tab counts what was asked for, not every flag.
  const fraud = mayList(you, "fraud") ? visible(p).filter((s) => open(s) && s.asked !== null).length : null;
  return { waiting: n("waiting"), second_look: n("second_look"), ban_proposed: n("ban_proposed"), fraud, appeal: n("appeal"), mine: n("mine") };
}

function row(p: Program, s: Sub): T.QueueRow {
  return {
    id: s.id, external_id: `ext-${s.id}`, title: s.title, username: s.username, name: s.name, status: s.status,
    claimed_secs: s.claimed, counted_secs: countedSecs(s), approved_secs: s.approved, submitted_ms: s.submitted, updated_ms: s.updated,
    round: s.round, notices: s.notices, infos: s.infos, claim: claimOf(s), appeal: s.appeal !== null, connected: s.connected,
    held: s.hold !== null, fraud: youIn(p).you.can.fraud && s.scores.length ? "scored" : s.asked ? "asked" : null, banned: s.banned,
    first_by: s.status === "second_look" ? (s.decision?.by ?? null) : null,
    decided: s.decision && { by: s.decision.by ?? null, outcome: s.decision.outcome, approved_secs: s.decision.approved_secs, at_ms: s.decision.at_ms },
    ban: s.proposal && (youIn(p).you.can.lead || s.proposal.by === ME.username) ? s.proposal : null,
    fraud_ask: s.asked && (youIn(p).you.can.fraud || s.asked.by === ME.username) ? { by: s.asked.by, note: s.asked.note } : null,
    fraud_score: youIn(p).you.can.fraud ? (s.scores.at(-1)?.score ?? null) : null,
    fraud_note: youIn(p).you.can.fraud ? (s.scores.at(-1)?.note ?? null) : null,
    appealed_ms: s.appeal?.at_ms ?? null,
  };
}

function list(p: Program, params: URLSearchParams): Sub[] {
  const show = (params.get("show") ?? "waiting") as T.Show;
  if (!LISTS[show]) fail(400, "There is no such list.");
  if (!mayList(youIn(p).you, show)) fail(403, "You can't open this list.");
  const q = params.get("q")?.toLowerCase();
  const flag = params.get("flag");
  const from = Date.parse(params.get("from") ?? "") || 0;
  const to = (Date.parse(params.get("to") ?? "") || Infinity) + 24 * HOUR;
  const sort = params.get("sort");
  return visible(p)
    .filter(LISTS[show])
    .filter((s) => !q || [s.title, s.username, `ext-${s.id}`].some((v) => v.toLowerCase().includes(q)))
    .filter((s) => !flag || (flag === "notice" ? s.notices > 0 : flag === "held" ? s.hold !== null : s.asked !== null || s.scores.length > 0))
    .filter((s) => s.submitted >= from && s.submitted < to)
    .sort((a, b) => (sort === "hours" ? b.claimed - a.claimed : sort === "newest" || (show === "done" && !sort) ? b.submitted - a.submitted : a.submitted - b.submitted));
}

function paged<R>(rows: R[], params: URLSearchParams, usual = 15): T.Paged<R> {
  const size = Math.min(100, Math.max(1, Number(params.get("size")) || usual));
  const page = Math.min(Math.max(1, Number(params.get("page")) || 1), Math.max(1, Math.ceil(rows.length / size)));
  return { total: rows.length, page, size, rows: rows.slice((page - 1) * size, page * size) };
}

function log(p: Program, s: Sub, text: string, detail: string | null = null) {
  s.history.push({ at_ms: Date.now(), by: ME.username, text, detail });
  s.updated = Date.now();
  s.version++;
}
const audit = (p: Program, text: string, detail: string | null = null) => void p.audit.unshift({ at_ms: Date.now(), by: ME.username, text, detail });

function workspace(p: Program, s: Sub, params: URLSearchParams): T.Workspace {
  const { you } = youIn(p);
  const claim = claimOf(s);
  const free = !claim || claim.mine;
  const named = new URLSearchParams(params);
  if (!named.has("show")) named.set("show", you.role === "fraud" ? "fraud" : "waiting");
  const ids = mayList(you, named.get("show") as T.Show) ? list(p, named).map((x) => x.id) : [];
  const at = ids.indexOf(s.id);
  const appeal = s.connected && s.appeal !== null && mayAppeal(p, s);
  const second = s.status === "second_look" && maySecond(p, s);
  const canDecide = you.can.review && !s.hold && free && (s.status === "waiting" || appeal);
  const canSecond = you.can.review && !s.hold && free && second;
  const { github_url, ...evidence } = detail(p, s);
  // Without the connection nothing of the record is read.
  const closed = { days: [], stretches: [], commits: [], checks: [], clear: [], others: [], kinds: [], proof: { on: false, requests: [] } };
  return {
    ...row(p, s),
    ...evidence,
    ...(s.connected ? {} : closed),
    program: { slug: p.slug, name: p.name },
    description: `${s.title} is a small made-up project for trying the review desk. It runs in the browser, remembers its settings, and has a short README that says how to start it.`,
    repo_url: github_url, demo_url: "https://example.test/demo", projects: [s.title.toLowerCase().replaceAll(" ", "-")],
    version: s.version,
    person: { username: s.username, name: s.name, timezone: "Europe/Stockholm", joined_ms: s.connected ? s.submitted - 200 * 24 * HOUR : null, computers: s.connected ? 2 : null },
    notes: s.notes,
    history: s.history,
    // A confirmed ban names its proposer to leads and the proposer only.
    decision: s.status === "second_look" ? null : s.decision?.outcome === "ban" && !you.can.lead && s.decision.by !== ME.username ? { ...s.decision, by: null } : s.decision,
    held: s.status === "second_look" ? s.decision : null,
    appeal: s.appeal,
    earlier: s.earlier,
    sent_back: s.sent_back,
    second_look: p.settings.second_look,
    replies: p.settings.replies,
    my_replies: p.replies[ME.username] ?? [],
    hold: s.hold && { ...s.hold, mine: s.hold.by === ME.username },
    fraud: you.can.fraud ? { asked: s.asked, scores: s.scores } : s.asked?.by === ME.username ? { asked: s.asked, scores: [] } : null,
    ban: you.can.lead || s.proposal?.by === ME.username ? s.proposal : null,
    fields: p.fields.filter((f) => !f.archived),
    first_answers: s.decision?.answers ?? [],
    around: at < 0 ? null : { prev: ids[at - 1] ?? null, next: ids[at + 1] ?? null, at: at + 1, total: ids.length },
    can: {
      claim: you.can.review && !s.hold && (s.status === "waiting" || second || appeal),
      decide: canDecide,
      second: canSecond,
      reopen: you.can.lead && !open(s) && s.status !== "withdrawn" && s.connected,
      hold: you.role !== "fraud" && open(s) && !s.hold,
      unhold: s.hold !== null && (you.can.lead || s.hold.by === ME.username),
      fraud_ask: you.role !== "fraud" && open(s),
      fraud_score: you.can.fraud && open(s),
      ban_propose: canDecide && s.status === "waiting" && !s.banned,
      ban_decide: you.can.lead && !s.hold && s.proposal !== null && s.proposal.by !== ME.username,
      ban_drop: !s.hold && s.proposal?.by === ME.username,
    },
  };
}

function decide(p: Program, s: Sub, body: Body, can: T.Workspace["can"]) {
  if (s.hold) fail(409, "This submission is on hold.", "held");
  if (body.version !== s.version) fail(409, "It changed while you were reading. Reload and try again.", "changed");
  const outcome = body.outcome as T.Outcome;
  if (outcome === "ban" ? !can.ban_propose : !can.decide) fail(403, "You can't decide this one.");
  const most = mostSecs(s.claimed, countedSecs(s), body.cuts);
  const approving = outcome === "approved";
  if (approving && (body.approved_secs ?? most) > most + 1) fail(400, "That is more than the counted time.");
  const fewer = approving && (body.approved_secs ?? most) < s.claimed;
  if ((outcome === "changes" || outcome === "rejected" || fewer) && !body.reasons.length) fail(400, "Choose at least one reason.");
  if ((!approving || fewer) && !body.message.trim()) fail(400, "Write a message to the participant.");
  if (outcome === "ban") {
    s.proposal = { message: body.message, note: body.note, days: body.days ?? null, by: ME.username, at_ms: Date.now() };
    s.status = "ban_proposed";
    log(p, s, "Proposed a ban");
  } else {
    if (outcome === "approved" && p.fields.some((f) => f.required && !f.archived && !body.answers?.[f.id])) fail(400, "Answer the required questions first.");
    const tookPart = s.appeal !== null && [s.decision?.by, s.confirmed].includes(ME.username);
    const secs = approving ? Math.min(body.approved_secs ?? most, most) : outcome === "rejected" ? 0 : null;
    s.decision = { ...decided(outcome, secs, ME.username, Date.now(), body.message, body.note), reasons: (body.reasons as string[]).map((code) => ({ code, text: REASON_TEXT[code] ?? code })), cuts: body.cuts, checks: detail(p, s).checks.filter((c) => (body.checks ?? []).includes(c.id)), answers: p.fields.filter((f) => body.answers?.[f.id] !== undefined).map((f) => ({ id: f.id, label: f.label, value: body.answers[f.id] })) };
    const again = p.settings.second_look && !s.appeal && (outcome === "rejected" || (outcome === "approved" && (secs! >= p.settings.second_look_hours * 3600 || s.asked !== null)));
    // Held only when somebody else could confirm it.
    const held = again && cover(p.members, ME.username).confirm;
    s.status = held ? "second_look" : outcome;
    s.approved = held ? null : secs;
    s.appeal = null;
    s.opened = body.opened ?? null;
    log(p, s, held ? "Gave a first opinion" : "Decided");
    if (again && !held) log(p, s, NO_SECOND);
    if (tookPart) log(p, s, NOBODY_UNINVOLVED);
  }
  s.claim = null;
  return { saved: true, status: s.status };
}

function ofSubmission(p: Program, s: Sub, action: string, request: string | undefined, body: Body) {
  const { can } = workspace(p, s, new URLSearchParams());
  const need = (ok: boolean) => ok || fail(403, "You can't do that here.");
  switch (action) {
    case "claim": {
      need(can.claim);
      const claim = claimOf(s);
      if (claim && !claim.mine && !body.take_over) fail(409, `${claim.by} is reviewing this.`, "claimed");
      s.claim = { by: ME.username, until: Date.now() + CLAIM_MS };
      return { claim: claimOf(s) };
    }
    case "release":
      if (s.claim?.by === ME.username) s.claim = null;
      break;
    case "decision":
      return decide(p, s, body, can);
    case "second":
      need(can.second);
      if (body.version !== s.version) fail(409, "It changed while you were reading. Reload and try again.", "changed");
      if (!body.agree && !body.note.trim()) fail(400, "Add the note.");
      s.status = body.agree ? s.decision!.outcome as T.Status : "waiting";
      s.approved = body.agree ? s.decision!.approved_secs : null;
      s.claim = null;
      log(p, s, body.agree ? "Confirmed" : "Sent back", body.note || null);
      if (body.agree) {
        s.confirmed = ME.username;
        if (s.decision!.by === ME.username) log(p, s, NO_SECOND);
      }
      break;
    case "notes":
      s.notes.push({ at_ms: Date.now(), by: ME.username, text: body.body });
      break;
    case "recheck":
      break;
    case "reopen":
      need(can.reopen);
      s.status = "waiting";
      s.approved = null;
      s.asked = null;
      s.confirmed = undefined;
      log(p, s, "Reopened", body.reason);
      break;
    case "proof":
      s.proof[Number(request)] = { status: body.decision, note: body.note || null };
      break;
    case "hold":
      need(can.hold);
      s.hold = { by: ME.username, at_ms: Date.now(), reason: body.reason };
      s.claim = null;
      log(p, s, "Put on hold", body.reason);
      audit(p, "Put a submission on hold", s.title);
      break;
    case "unhold":
      need(can.unhold);
      s.hold = null;
      log(p, s, "Released the hold");
      audit(p, "Released a hold", s.title);
      break;
    case "fraud":
      if (body.ask) {
        need(can.fraud_ask);
        s.asked = { by: ME.username, at_ms: Date.now(), note: body.note };
      } else {
        need(can.fraud_score);
        s.scores.push({ score: body.score, note: body.note, by: ME.username, at_ms: Date.now(), round: s.round });
        s.asked = null;
      }
      break;
    case "ban":
      if (request === undefined && body.drop) {
        need(can.ban_drop);
        if (body.version !== s.version) fail(409, "It changed while you were reading. Reload and try again.", "changed");
        s.proposal = null;
        if (s.status === "ban_proposed") s.status = "waiting";
        log(p, s, "Took back the ban proposal");
        break;
      }
      need(can.ban_decide);
      if (body.confirm) {
        s.status = "rejected";
        s.approved = 0;
        s.banned = true;
        const p_ = s.proposal!;
        s.decision = decided("ban", 0, p_.by, Date.now(), p_.message, p_.note);
        p.bans.push({ id: state().next++, username: s.username, message: p_.message, note: p_.note, proposed_by: p_.by, confirmed_by: ME.username, at_ms: Date.now(), until_ms: p_.days ? Date.now() + p_.days * 24 * HOUR : null, lifted: null, submission_id: s.id });
      } else s.status = "waiting";
      s.proposal = null;
      log(p, s, body.confirm ? "Confirmed the ban" : "Overturned the ban proposal", body.note);
      break;
    default:
      missing();
  }
  return { saved: true, status: s.status };
}

function logRows(p: Program, params: URLSearchParams): T.Log {
  const { you } = youIn(p);
  const [who, outcome, q] = [params.get("reviewer"), params.get("outcome"), params.get("q")?.toLowerCase()];
  const rows: T.LogRow[] = visible(p)
    .filter((s) => s.decision && (you.can.lead || s.decision.by === ME.username))
    .filter((s) => (!who || s.decision!.by === who) && (!outcome || s.decision!.outcome === outcome) && (!q || [s.title, s.username].some((v) => v.toLowerCase().includes(q))))
    .map((s) => ({
      id: s.id * 10, submission_id: s.id, title: s.title, username: s.username, reviewer: s.decision!.by!, outcome: s.decision!.outcome,
      kind: "decision", state: s.status === "second_look" ? "held" : "final", round: s.round, claimed_secs: s.claimed,
      approved_secs: s.decision!.approved_secs, message: s.decision!.message, note: s.decision!.note ?? "", opened: s.opened, at_ms: s.decision!.at_ms,
    }))
    .sort((a, b) => b.at_ms - a.at_ms);
  const reviewers = p.members.filter((m) => you.can.lead || m.username === ME.username).map(({ username, name }) => ({ username, name }));
  return { ...paged(rows, params, 50), reviewers };
}

function stats(p: Program, params: URLSearchParams): T.Stats {
  const { you } = youIn(p);
  const days = Number(params.get("days") ?? 30);
  const since = days ? Date.now() - days * 24 * HOUR : 0;
  const done = visible(p).filter((s) => s.decision && s.decision.at_ms >= since);
  const tally = (subs: Sub[]) => ({
    approved: subs.filter((s) => s.decision!.outcome === "approved").length,
    changes: subs.filter((s) => s.decision!.outcome === "changes").length,
    rejected: subs.filter((s) => s.decision!.outcome === "rejected").length,
  });
  const byDay = Map.groupBy(done, (s) => new Date(s.decision!.at_ms).toISOString().slice(0, 10));
  const waiting = visible(p).filter(LISTS.waiting);
  return {
    days,
    totals: {
      ...tally(done), waiting: waiting.length, approved_secs: done.reduce((n, s) => n + (s.approved ?? 0), 0),
      claimed_secs: done.reduce((n, s) => n + s.claimed, 0), median_wait_secs: 14 * 3600,
      oldest_ms: waiting.length ? Math.min(...waiting.map((s) => s.submitted)) : null,
    },
    by_day: [...byDay].sort().map(([day, subs]) => ({ day, ...tally(subs) })),
    reviewers: p.members
      .filter((m) => m.role !== "fraud" && (you.can.lead || m.username === ME.username))
      .map((m) => {
        const theirs = done.filter((s) => s.decision!.by === m.username);
        const last_ms = theirs.length ? Math.max(...theirs.map((s) => s.decision!.at_ms)) : null;
        // Second looks are not kept apart here; these two figures are only for show.
        return { username: m.username, name: m.name, ...tally(theirs), confirmed: m.markers.includes("final") ? 3 : 0, sent_back: m.markers.includes("final") ? 1 : 0, median_secs: theirs.length ? 300 + theirs.length * 12 : null, last_ms };
      }),
  };
}

function team(p: Program, action: string | undefined, body: Body, you: T.You) {
  if (action !== "remove" && !you.can.lead) fail(403, "Only a lead can do that.");
  if (action === "invite") {
    const code = `demo-${state().next++}`;
    p.invites.push({ id: state().next, code, role: body.role, by: ME.username, expires_ms: Date.now() + 7 * 24 * HOUR });
    audit(p, "Made an invite", body.role);
    return { url: `/review/join/${code}` };
  }
  if (action === "uninvite") p.invites = p.invites.filter((i) => i.id !== body.id);
  else {
    const member = p.members.find((m) => m.username === body.username) ?? missing();
    if (!you.can.lead && member.username !== ME.username) fail(403, "Only a lead can do that.");
    const lastLead = member.role === "lead" && p.members.filter((m) => m.role === "lead").length === 1;
    if (lastLead && (action === "remove" || (action === "role" && body.role !== "lead"))) fail(409, "A program needs a lead.");
    if (action === "role") member.role = body.role;
    else if (action === "markers") member.markers = body.markers;
    else if (action === "remove") p.members = p.members.filter((m) => m !== member);
    else missing();
    audit(p, `Team: ${action}`, member.username);
  }
  return { saved: true };
}

function developers(p: Program, action: string | undefined, body: Body): unknown {
  const d = p.dev;
  const id = () => state().next++;
  const delivery = (webhook_id: number, event: string) =>
    d.deliveries.unshift({ id: id(), webhook_id, event, submission_id: null, state: "sent", attempts: 1, last_status: 200, last_error: null, created_ms: Date.now() });
  if (action === "addresses") d.addresses = body.addresses;
  else if (action === "form") d.form_url = body.url;
  else if (action === "secret") return (d.has_secret = true), { client_secret: `pls_demo_${id()}` };
  else if (action === "keys") {
    const prefix = `kp_demo${id()}`;
    d.keys.push({ prefix, name: body.name, created_ms: Date.now(), last_used_ms: null });
    return { key: `${prefix}_not_a_real_key`, prefix };
  } else if (action === "keys/revoke") d.keys = d.keys.filter((k) => k.prefix !== body.prefix);
  else if (action === "webhooks") {
    const hook = { id: id(), url: body.url, created_ms: Date.now(), off_reason: null, last_status: null, last_attempt_ms: null };
    d.webhooks.push(hook);
    return { id: hook.id, secret: "whsec_demo" };
  } else if (action === "webhooks/delete") d.webhooks = d.webhooks.filter((w) => w.id !== body.id);
  else if (action === "webhooks/test") delivery((d.webhooks.find((w) => w.id === body.id) ?? missing()).id, "webhook.test");
  else if (action === "deliveries/resend") {
    const again = d.deliveries.find((x) => x.id === body.id) ?? missing();
    Object.assign(again, { state: "sent", attempts: 1, last_status: 200, last_error: null });
  } else missing();
  audit(p, "Developer settings changed", action);
  if (action === "form") return { form_url: d.form_url };
  return action === "addresses" ? { disconnected: 0 } : { saved: true };
}

const CHANGED: Record<string, string> = { guidelines: "Changed the guidelines", settings: "Changed the settings", fields: "Changed the review fields", bans: "Lifted a ban" };

function ofProgram(p: Program, rest: string, params: URLSearchParams, body: Body | null): unknown {
  const { you } = youIn(p);
  const lead = () => you.can.lead || fail(403, "Only a lead can do that.");
  const [, head = "", tail] = rest.match(/^\/?([^/]*)\/?(.*)$/)!;
  const submission = rest.replace(/\/ban\/drop$/, "/ban").match(/^\/submissions\/(\d+)(?:\/(\w+)(?:\/(\d+))?)?$/);
  if (submission) {
    const s = visible(p).find((x) => x.id === Number(submission[1])) ?? missing();
    return body ? ofSubmission(p, s, submission[2], submission[3], rest.endsWith("/ban/drop") ? { ...body, drop: true } : body) : workspace(p, s, params);
  }
  if (!body) {
    if (head === "") {
      return {
        slug: p.slug, name: p.name, verified: p.verified, you, csrf: CSRF,
        programs: state().programs.filter((x) => x.members.some((m) => m.username === ME.username)).map(({ slug, name }) => ({ slug, name })),
        counts: counts(p, you), guidelines: { version: p.guidelines.version, read: p.guidelines.read[ME.username] ?? 0 },
        second_look: p.settings.second_look, members: p.members.length,
      } satisfies T.Desk;
    }
    if (head === "queue") {
      const all = list(p, params);
      const oldest = all.length && params.get("show") !== "done" ? Math.min(...all.map((s) => s.submitted)) : null;
      return { counts: counts(p, you), oldest_ms: oldest, ...paged(all.map((s) => row(p, s)), params) };
    }
    if (head === "log") return logRows(p, params);
    if (head === "stats") return stats(p, params);
    if (head === "audit") return lead(), paged(p.audit, params, 50);
    if (head === "bans") return lead(), { rows: p.bans };
    if (head === "replies") return { team: p.settings.replies, mine: p.replies[ME.username] ?? [] };
    if (head === "guidelines") return { text: p.guidelines.text, version: p.guidelines.version, read: p.guidelines.read[ME.username] ?? 0 };
    if (head === "settings") {
      const { checks_off, ...settings } = p.settings;
      const checks = [["regular_input", "Even input", "notice"], ["long_day", "Very long day", "notice"], ["commit_dates", "Commit dates", "info"]] as const;
      return lead(), { ...settings, slug: p.slug, verified: p.verified, fields: p.fields, checks: checks.map(([id, title, level]) => ({ id, title, level, explanation: "A fixed rule with a fixed limit.", on: !checks_off.includes(id) })) };
    }
    if (head === "developers") return lead(), p.dev;
    if (head === "team") {
      const decidedBy = (u: string) => p.subs.filter((s) => s.decision?.by === u);
      const last = (u: string) => decidedBy(u).reduce<number | null>((n, s) => Math.max(n ?? 0, s.decision!.at_ms), null);
      return {
        members: p.members.map((m) => ({ ...m, you: m.username === ME.username, decided: decidedBy(m.username).length, last_ms: last(m.username) })),
        invites: you.can.lead ? p.invites.map(({ code: _code, ...i }) => i) : [],
        reviewed: p.members.filter((m) => last(m.username)).map((m) => ({ username: m.username, decided: decidedBy(m.username).length, last_ms: last(m.username)! })),
      };
    }
    missing();
  }
  if (head === "next") {
    if (!you.can.review) fail(403, "You can't review.");
    const show = (body.show ?? "waiting") as T.Show;
    const found = list(p, new URLSearchParams({ show })).find((s) => !s.hold && (!claimOf(s) || claimOf(s)!.mine) && (s.status === "second_look" ? maySecond(p, s) : !s.appeal || mayAppeal(p, s)));
    if (found) found.claim = { by: ME.username, until: Date.now() + CLAIM_MS };
    return { id: found?.id ?? null };
  }
  if (head === "team") return team(p, tail, body, you);
  if (head === "guidelines" && tail === "read") {
    if (body.version !== p.guidelines.version) fail(409, "The guidelines changed while you were reading. Reload and read them again.", "changed");
    p.guidelines.read[ME.username] = body.version;
  } else if (head === "replies") p.replies[ME.username] = body.replies;
  else {
    lead();
    if (head === "guidelines") {
      p.guidelines.text = body.text;
      if (body.read_again) p.guidelines.version++;
    } else if (head === "settings") {
      const { csrf: _csrf, ...settings } = body;
      p.settings = settings as T.SettingsForm;
      p.name = settings.name;
    } else if (head === "fields") {
      const kept = body.fields as T.Field[];
      p.fields = [...kept.map((f) => ({ ...f, id: f.id || `field_${state().next++}` })), ...p.fields.filter((f) => !kept.some((k) => k.id === f.id)).map((f) => ({ ...f, archived: true }))];
    } else if (head === "bans" && tail === "lift") {
      const ban = p.bans.find((b) => b.id === body.id) ?? missing();
      if (!String(body.reason).trim()) fail(400, "Say why.");
      ban.lifted = { at_ms: Date.now(), by: ME.username, reason: body.reason };
    } else if (head === "developers") return developers(p, tail, body);
    else missing();
    audit(p, CHANGED[head] ?? `Changed ${head}`);
  }
  return { saved: true };
}

function route(method: "GET" | "POST", path: string, body: Body): unknown {
  const url = new URL(path, "http://demo.invalid");
  const s = state();
  if (method === "POST" && body.csrf !== CSRF) fail(403, "This form expired. Reload the page and try again.");
  const mine = s.programs.filter((p) => p.members.some((m) => m.username === ME.username));

  if (url.pathname === "/api/programs") {
    if (method === "GET") {
      return {
        user: ME, csrf: CSRF, can_create: mine.filter((p) => youIn(p).member.role === "lead").length < 5,
        programs: mine.map((p) => ({ slug: p.slug, name: p.name, role: youIn(p).member.role, verified: p.verified, waiting: visible(p).filter(LISTS.waiting).length })),
      };
    }
    const slug = String(body.slug).trim();
    if (!/^[a-z0-9][a-z0-9-]{1,39}$/.test(slug) || slug === "join") fail(400, "Use 2 to 40 small letters, numbers and dashes for the address.");
    if (s.programs.some((p) => p.slug === slug)) fail(409, "That address is taken.");
    if (!String(body.name).trim()) fail(400, "Add the name.");
    const fresh = seed().programs[0];
    s.programs.push({ ...fresh, slug, name: String(body.name).trim(), verified: false, subs: [], members: [fresh.members[0]], settings: { ...fresh.settings, name: String(body.name).trim() } });
    return { slug };
  }
  const invite = url.pathname.match(/^\/api\/programs\/invites\/([^/]+)$/);
  if (invite) {
    const p = s.programs.find((x) => x.invites.some((i) => i.code === invite[1] && i.expires_ms > Date.now())) ?? missing();
    const found = p.invites.find((i) => i.code === invite[1])!;
    const member = p.members.some((m) => m.username === ME.username);
    if (method === "GET") return { program: { slug: p.slug, name: p.name }, role: found.role, expires_ms: found.expires_ms, member };
    if (!member) p.members.push({ ...ME, role: found.role, markers: [], since_ms: Date.now() });
    p.invites = p.invites.filter((i) => i !== found);
    return { slug: p.slug };
  }
  const program = url.pathname.match(/^\/api\/programs\/([^/]+)(\/.*)?$/);
  const p = mine.find((x) => x.slug === decodeURIComponent(program?.[1] ?? "")) ?? missing();
  return ofProgram(p, program![2] ?? "", url.searchParams, method === "POST" ? body : null);
}

export const demoSend: Send = async (method, path, body, caller) => {
  if (caller.cookie === "out") fail(401, "Sign in first.");
  // A copy, so pages never hold the memory itself.
  return structuredClone(route(method, path, (body ?? {}) as Body));
};

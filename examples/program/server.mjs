// "Summer Games": a pretend program that plugs into Parallax. No dependencies. Everything is kept in memory.
// See README.md to run it, and the guide: site/src/content/docs/docs/programs.md
import { createHash, createHmac, randomBytes, timingSafeEqual } from "node:crypto";
import { createServer } from "node:http";

const need = (name) => process.env[name] || fail(`set ${name}`);
const fail = (why) => { console.error(why); process.exit(1); };
const PARALLAX = need("PARALLAX_URL").replace(/\/$/, "");
const CLIENT_ID = need("CLIENT_ID"), CLIENT_SECRET = need("CLIENT_SECRET");
const PROGRAM_KEY = need("PROGRAM_KEY"), WEBHOOK_SECRET = need("WEBHOOK_SECRET");
const PORT = Number(process.env.PORT || 8788);
const SELF = `http://127.0.0.1:${PORT}`;
const REDIRECT = `${SELF}/callback`;

const sessions = new Map(); // cookie value -> { csrf, flow, token, me }
const entries = new Map(); // external_id -> { owner, sent, out, closed }
const delivered = new Set(); // Parallax-Delivery ids already handled
const random = () => randomBytes(32).toString("base64url"); // 43 characters, the shortest PKCE allows

// HTML: every ${value} is escaped unless it was made by html`` itself.
class Html { constructor(text) { this.text = text; } }
const escape = (v) => String(v ?? "").replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const render = (v) => (Array.isArray(v) ? v.map(render).join("") : v instanceof Html ? v.text : escape(v));
const html = (parts, ...values) => new Html(parts.reduce((all, part, i) => all + render(values[i - 1]) + part));
const hours = (secs) => `${Math.floor(secs / 3600)}h ${Math.floor((secs % 3600) / 60)}m`;
const daysAgo = (n) => new Date(Date.now() - n * 86_400_000).toISOString().slice(0, 10);

function send(res, status, title, body, headers = {}) {
  const page = html`<!doctype html><meta charset="utf-8"><title>${title}</title>
<style>body{font:16px/1.5 sans-serif;max-width:40rem;margin:2rem auto;padding:0 1rem}input,textarea{display:block;width:100%}input[type=checkbox]{display:inline;width:auto}</style>
<h1>Summer Games</h1>${body}`;
  res.writeHead(status, {
    "content-type": "text/html; charset=utf-8",
    "content-security-policy": "default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; frame-ancestors 'none'",
    "cache-control": "no-store",
    "referrer-policy": "no-referrer",
    ...headers,
  });
  res.end(page.text);
}
const redirect = (res, to, headers = {}) => res.writeHead(303, { location: to, ...headers }).end();
const problem = (res, status, why) => send(res, status, "Problem", html`<p role="alert">${why}</p><p><a href="/">Back</a></p>`);

async function readBody(req) {
  const chunks = [];
  let size = 0;
  for await (const chunk of req) {
    if ((size += chunk.length) > 256 * 1024) throw new Error("request too large");
    chunks.push(chunk);
  }
  return Buffer.concat(chunks);
}

function session(req) {
  const id = /(?:^|; )summer_games=([\w-]+)/.exec(req.headers.cookie ?? "")?.[1];
  return sessions.get(id);
}
function newSession(data) {
  const id = random();
  sessions.set(id, { csrf: random(), ...data });
  return { "set-cookie": `summer_games=${id}; HttpOnly; SameSite=Lax; Path=/` };
}

/** A call to Parallax. `auth` is the participant's token or the program's key. */
async function parallax(path, auth, body) {
  const res = await fetch(PARALLAX + path, {
    method: body ? "POST" : "GET",
    headers: { authorization: `Bearer ${auth}`, ...(body && { "content-type": "application/json" }) },
    body: body && JSON.stringify(body),
    signal: AbortSignal.timeout(10_000),
  });
  const data = await res.json().catch(() => ({ error: "Parallax gave no readable answer." }));
  return { status: res.status, ok: res.ok, data };
}

/** Sends the person to the consent page. `state` and the PKCE verifier stay in their own session. */
function connect(res) {
  const flow = { state: random(), verifier: random() };
  const query = new URLSearchParams({
    client_id: CLIENT_ID, redirect_uri: REDIRECT, response_type: "code", scope: "profile read review", state: flow.state,
    code_challenge: createHash("sha256").update(flow.verifier).digest("base64url"), code_challenge_method: "S256",
  });
  redirect(res, `${PARALLAX}/oauth/authorize?${query}`, newSession({ flow }));
}

async function callback(req, res, query) {
  const s = session(req);
  const flow = s?.flow;
  if (!flow || query.get("state") !== flow.state) return problem(res, 400, "This answer does not belong to your visit. Connect again.");
  delete s.flow; // one use
  if (query.get("error")) return problem(res, 400, "You did not connect Parallax.");
  const answer = await fetch(`${PARALLAX}/oauth/token`, {
    method: "POST",
    body: new URLSearchParams({
      grant_type: "authorization_code", code: query.get("code") ?? "", redirect_uri: REDIRECT,
      client_id: CLIENT_ID, client_secret: CLIENT_SECRET, code_verifier: flow.verifier,
    }),
  });
  if (!answer.ok) {
    console.error(`token refused: ${(await answer.json().catch(() => ({}))).error}`);
    return problem(res, 502, "Parallax did not give a token. Connect again.");
  }
  const { access_token: token } = await answer.json();
  const me = await parallax("/api/v1/authenticated/me", token);
  if (!me.ok) return problem(res, 502, "Could not read who you are.");
  // A new cookie after signing in, so one that was planted earlier is worth nothing.
  redirect(res, "/", newSession({ token, me: me.data }));
}

async function home(res, s, query) {
  if (!s?.token) return send(res, 200, "Summer Games", html`<p>Make a game, send it in.</p><p><a href="/connect">Connect Parallax</a></p>`);
  const from = query.get("from") || daysAgo(14), to = query.get("to") || daysAgo(0);
  const range = new URLSearchParams({ start_date: from, end_date: to });
  const total = await parallax(`/api/v1/authenticated/hours?${range}`, s.token);
  // `start` and `end` are times here, and a bare date means its midnight: ask to the last second of the day.
  const window = new URLSearchParams({ start: from, end: `${to}T23:59:59Z` });
  const list = await parallax(`/api/v1/authenticated/projects?${window}`, s.token);
  if (total.status === 401 || list.status === 401) {
    s.token = s.me = undefined; // the person removed the program, or the token ran out
    return send(res, 200, "Connect again", html`<p>Parallax is not connected any more.</p><p><a href="/connect">Connect Parallax</a></p>`);
  }
  if (!total.ok || !list.ok) return problem(res, 502, total.data.error ?? list.data.error);

  const mine = [...entries].filter(([, e]) => e.owner === s.me.id);
  const again = entries.get(query.get("again"));
  const old = again?.owner === s.me.id ? again.sent : undefined;
  const csrf = html`<input type="hidden" name="csrf" value="${s.csrf}">`;
  const field = (name, label, value) => html`<label>${label}<input name="${name}" value="${value}" required></label>`;
  send(res, 200, "Summer Games", html`<p>Connected as ${s.me.username}.</p>
<h2>Your hours</h2>
<form><label>From<input type="date" name="from" value="${from}"></label><label>To<input type="date" name="to" value="${to}"></label><button>Show</button></form>
<p>Counted from ${from} to ${to} (UTC days): <strong data-total="${total.data.total_seconds}">${hours(total.data.total_seconds)}</strong></p>
<ul>${list.data.projects.map((p) => html`<li data-project="${p.name}" data-secs="${p.total_seconds}">${p.name}: ${hours(p.total_seconds)}</li>`)}</ul>
<h2>${old ? "Send again" : "Send a game in"}</h2>
<form method="post" action="/submit">${csrf}
<input type="hidden" name="external_id" value="${old ? old.external_id : `sg-${random()}`}">
${field("title", "Title", old?.title)}
<label>Description<textarea name="description" required>${old?.description}</textarea></label>
${field("repo_url", "Repository link", old?.repo_url)}
${field("demo_url", "Demo link", old?.demo_url)}
<fieldset><legend>Projects</legend>${list.data.projects.map((p) => html`<label><input type="checkbox" name="projects" value="${p.name}" ${old?.projects.includes(p.name) ? "checked" : ""}> ${p.name}</label>`)}</fieldset>
<p>The days below are in your own time zone.</p>
${field("from", "First day", old?.from ?? from)}
${field("to", "Last day", old?.to ?? to)}
<button>Send</button></form>
<h2>Your submissions</h2>
${mine.map(([id, e]) => entry(id, e, csrf))}`);
}

function entry(externalId, { sent, out, closed }, csrf) {
  const d = out.decision;
  const canAppeal = !closed && out.appeal_until_ms > Date.now();
  return html`<section data-entry="${externalId}" data-status="${out.status}" data-round="${out.round}" data-approved="${out.approved_secs}" data-closed="${closed ? "yes" : "no"}">
<h3>${out.title}</h3>
<p>${out.status}, round ${out.round}. Claimed ${hours(out.claimed_secs)}${out.approved_secs == null ? "" : `, approved ${hours(out.approved_secs)}`}.</p>
${d ? html`<p>${d.message}</p><ul>${d.reasons.map((r) => html`<li>${r.text}</li>`)}</ul>` : ""}
${out.appeal && !out.appeal.answered_ms ? html`<p>Your appeal is waiting.</p>` : ""}
${closed ? html`<p>You removed this program from Parallax, so this cannot be reviewed.</p>` : ""}
${out.status === "changes" && sent ? html`<p><a href="/?again=${externalId}">Fix it and send again</a></p>` : ""}
${canAppeal ? html`<form method="post" action="/appeal">${csrf}<input type="hidden" name="external_id" value="${externalId}">
<label>Why should we look again?<textarea name="text" required></textarea></label><button>Appeal</button></form>` : ""}
</section>`;
}

async function submit(res, s, form) {
  const sent = Object.fromEntries(["external_id", "title", "description", "repo_url", "demo_url", "from", "to"].map((k) => [k, form.get(k) ?? ""]));
  sent.projects = form.getAll("projects");
  const before = entries.get(sent.external_id);
  if (before && before.owner !== s.me.id) return problem(res, 403, "That is not your submission.");
  // The participant is who signed in here, never something the form says.
  const { status, ok, data } = await parallax("/api/v1/program/submissions", PROGRAM_KEY, { ...sent, participant: s.me.id });
  if (!ok) return problem(res, status, data.error);
  entries.set(sent.external_id, { owner: s.me.id, sent, out: data });
  console.log(`submission ${data.id} ${status === 201 ? "sent" : "repeated"}, round ${data.round}`);
  redirect(res, "/");
}

async function appeal(res, s, form) {
  // A real program decides here whether it wants to pass an appeal on at all.
  const e = entries.get(form.get("external_id"));
  if (e?.owner !== s.me.id) return problem(res, 404, "There is no such submission.");
  const { status, ok, data } = await parallax(`/api/v1/program/submissions/${e.out.id}/appeal`, PROGRAM_KEY, { text: form.get("text") });
  if (!ok) return problem(res, status, data.error);
  e.out = data;
  console.log(`submission ${data.id} appealed`);
  redirect(res, "/");
}

function store(event, data) {
  if (!data.external_id) return; // webhook.test
  const e = entries.get(data.external_id) ?? { owner: data.participant.id };
  // Deliveries can arrive out of order. Never replace newer news with older.
  if (e.out && data.updated_ms < e.out.updated_ms) return;
  if (!e.out || data.round !== e.out.round) e.closed = false;
  e.out = data;
  if (event === "submission.closed") e.closed = true;
  entries.set(data.external_id, e);
}

/** `POST /parallax`: nothing in the request is believed before the signature over the raw bytes checks out. */
async function webhook(req, res) {
  const raw = await readBody(req);
  const timestamp = req.headers["parallax-timestamp"] ?? "";
  const expected = Buffer.from("v1=" + createHmac("sha256", WEBHOOK_SECRET).update(`${timestamp}.`).update(raw).digest("hex"));
  const given = Buffer.from(req.headers["parallax-signature"] ?? "");
  const refuse = (why) => { console.log(`webhook refused: ${why}`); res.writeHead(401).end(); };
  if (given.length !== expected.length || !timingSafeEqual(given, expected)) return refuse("bad signature");
  if (!(Math.abs(Date.now() / 1000 - Number(timestamp)) <= 300)) return refuse("too old");
  const id = req.headers["parallax-delivery"];
  if (delivered.has(id)) {
    console.log(`webhook ${id} repeated, ignored`);
    return res.writeHead(200).end();
  }
  const { event, data } = JSON.parse(raw);
  store(event, data);
  delivered.add(id); // only once it is stored, so a failure is tried again
  console.log(`webhook ${id} ${event} accepted${data.id ? ` for submission ${data.id}` : ""}`);
  res.writeHead(200).end();
}

async function handle(req, res) {
  const url = new URL(req.url, SELF);
  const route = `${req.method} ${url.pathname}`;
  if (route === "POST /parallax") return webhook(req, res);
  if (route === "GET /connect") return connect(res);
  if (route === "GET /callback") return callback(req, res, url.searchParams);
  if (route === "GET /") return home(res, session(req), url.searchParams);
  if (route === "POST /submit" || route === "POST /appeal") {
    const s = session(req);
    const form = new URLSearchParams(String(await readBody(req)));
    if (!s?.me || form.get("csrf") !== s.csrf) return problem(res, 403, "Open the page again and retry.");
    return route === "POST /submit" ? submit(res, s, form) : appeal(res, s, form);
  }
  problem(res, 404, "There is no such page.");
}

createServer((req, res) => {
  handle(req, res).catch((error) => {
    console.error(`${req.method} failed: ${error.message}`); // no URL: it can hold a sign-in code
    if (!res.headersSent) problem(res, 500, "Something went wrong.");
  });
}).listen(PORT, "127.0.0.1", () => console.log(`Summer Games at ${SELF}, return address ${REDIRECT}, webhook ${SELF}/parallax`));

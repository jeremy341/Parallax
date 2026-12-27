// End to end: a new database, a real parallax-server, the example program, and people clicking through it over HTTP.
// node examples/program/e2e.mjs --db <Postgres URL> --server <parallax-server binary> [--psql <command>]
// The same can come from DATABASE_URL, PARALLAX_SERVER and PSQL. --psql is for a psql that is not on this computer's
// path, such as "docker exec -i <container> psql -U postgres"; it is then given the database's name only.
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { createHmac, randomBytes } from "node:crypto";
import { copyFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const { values: args } = parseArgs({ options: { db: { type: "string" }, server: { type: "string" }, psql: { type: "string" } } });
const DB_URL = args.db ?? process.env.DATABASE_URL;
const BINARY = args.server ?? process.env.PARALLAX_SERVER;
const PSQL = args.psql ?? process.env.PSQL;
if (!DB_URL || !BINARY) {
  console.error("usage: node e2e.mjs --db <Postgres URL> --server <parallax-server> [--psql <command>]");
  process.exit(2);
}
const PARALLAX = `http://127.0.0.1:${process.env.PARALLAX_PORT || 8793}`;
const PROGRAM = `http://127.0.0.1:${process.env.PROGRAM_PORT || 8794}`;
const HERE = dirname(fileURLToPath(import.meta.url));
const SEED = join(HERE, "../../tracker/crates/server/tests/seed/review_demo.mjs");
const database = `parallax_e2e_${randomBytes(4).toString("hex")}`;
const temp = mkdtempSync(join(tmpdir(), "parallax-e2e-"));
const databaseUrl = Object.assign(new URL(DB_URL), { pathname: `/${database}` }).href;
const started = Date.now();
const children = [];
let created = false;
let steps = 0;
const step = (text) => console.log(`${String(++steps).padStart(2)}. [${((Date.now() - started) / 1000).toFixed(1).padStart(5)}s] ${text}`);

// ---- processes and the database ----

function run(command, argv, options = {}) {
  const out = spawnSync(command, argv, { encoding: "utf8", maxBuffer: 64 * 1024 * 1024, ...options });
  if (out.status !== 0) throw new Error(`${basename(command)} failed: ${out.stderr || out.stdout || out.error}`);
  return out.stdout;
}
function psql(name, sql) {
  const [command, ...first] = PSQL ? PSQL.split(" ") : ["psql"];
  const target = PSQL ? name : Object.assign(new URL(DB_URL), { pathname: `/${name}` }).href;
  run(command, [...first, "-q", "-v", "ON_ERROR_STOP=1", "-d", target], { input: sql });
}
/** The caller's environment without anything that would change how either server behaves. */
function environment(extra) {
  const clean = Object.entries(process.env).filter(([k]) => !/^(PARALLAX_|HCA_)|^(DATABASE_URL|PUBLIC_URL|BIND|PORT)$/.test(k));
  return { ...Object.fromEntries(clean), ...extra };
}
function start(command, argv, env) {
  const child = spawn(command, argv, { env: environment(env), cwd: temp });
  child.log = "";
  const keep = (chunk) => (child.log += chunk);
  child.stdout.on("data", keep);
  child.stderr.on("data", keep);
  child.done = new Promise((resolve) => child.on("close", resolve).on("error", resolve));
  children.push(child);
  return child;
}
async function until(what, check, seconds = 40) {
  const end = Date.now() + seconds * 1000;
  for (;;) {
    const found = await check();
    if (found) return found;
    if (Date.now() > end) throw new Error(`waited ${seconds}s for ${what}`);
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
}
const answers = (url) => fetch(url).then(() => true, () => false);
async function serve(name, url, child) {
  await until(`${name} to start`, async () => {
    if (child.exitCode !== null) throw new Error(`${name} stopped:\n${child.log}`);
    return answers(url);
  });
}

let cleaning;
function cleanUp() {
  return (cleaning ??= (async () => {
    for (const child of children) child.kill();
    await Promise.all(children.map((child) => child.done));
    try {
      if (created) psql("postgres", `DROP DATABASE IF EXISTS ${database} WITH (FORCE)`);
    } finally {
      rmSync(temp, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
    }
  })());
}

// ---- a browser small enough to read: cookies, no redirects followed by itself ----

class Person {
  cookies = new Map();
  async go(url, { form, json, headers = {} } = {}) {
    const target = new URL(url, PARALLAX);
    const jar = this.cookies.get(target.origin) ?? new Map();
    this.cookies.set(target.origin, jar);
    const body = form ? new URLSearchParams(form) : json && JSON.stringify(json);
    const res = await fetch(target, {
      method: body ? "POST" : "GET",
      redirect: "manual",
      body,
      headers: {
        cookie: [...jar].map(([k, v]) => `${k}=${v}`).join("; "),
        ...(body && { origin: target.origin }),
        ...(json && { "content-type": "application/json" }),
        ...headers,
      },
    });
    for (const line of res.headers.getSetCookie()) {
      const [, name, value] = /^([^=]+)=([^;]*)/.exec(line);
      if (value) jar.set(name, value);
      else jar.delete(name);
    }
    const text = await res.text();
    const isJson = res.headers.get("content-type")?.startsWith("application/json");
    return { status: res.status, location: res.headers.get("location"), text, data: isJson ? JSON.parse(text) : undefined };
  }

  /** Follows redirects, also to another site, until a page answers. */
  async follow(url, options) {
    let res = await this.go(url, options);
    let at = new URL(url, PARALLAX);
    while (res.status >= 300 && res.status < 400) {
      at = new URL(res.location, at);
      res = await this.go(at);
    }
    return { ...res, url: at };
  }
}

const unescape = (s) => s.replace(/&#(\d+);/g, (_, n) => String.fromCharCode(n)).replaceAll("&amp;", "&").replaceAll("&quot;", '"');
const hidden = (page) =>
  Object.fromEntries([...page.matchAll(/<input type="hidden" name="(\w+)" value="([^"]*)"/g)].map((m) => [m[1], unescape(m[2])]));
function expect(res, status, what) {
  assert.equal(res.status, status, `${what}: got ${res.status} ${res.text.slice(0, 400)}`);
  return res.data ?? res.text;
}

/** Signs in on Parallax through the test sign-in page. */
async function signIn(name) {
  const person = new Person();
  const mock = await person.follow("/auth/login?next=/api/programs");
  expect(mock, 200, "the test sign-in page");
  const form = { ...hidden(mock.text.slice(mock.text.lastIndexOf("<form"))), action: "approve", name, email: `${name}@demo.test` };
  expect(await person.follow("/mock-auth/oauth/authorize", { form }), 200, `signing in as ${name}`);
  person.csrf = expect(await person.go("/api/programs"), 200, "their programs").csrf;
  return person;
}
/** A write in the dashboard's API. */
const write = async (person, path, body, status = 200) =>
  expect(await person.go(path, { json: { csrf: person.csrf, ...body } }), status, `POST ${path}`);
const read = async (person, path, status = 200) => expect(await person.go(path), status, `GET ${path}`);
/** A call with a program's key or a token. */
const api = (auth, path, json) => new Person().go(path, { json, headers: { authorization: `Bearer ${auth}` } });

/** The program has guidelines: a reviewer says they read them before claiming or deciding. */
async function readGuidelines(person) {
  const { version } = await read(person, "/api/programs/games/guidelines");
  await write(person, "/api/programs/games/guidelines/read", { version });
}
const day = (ago) => new Date(Date.now() - ago * 86_400_000).toISOString().slice(0, 10);
const nextDay = (date) => new Date(Date.parse(date) + 86_400_000).toISOString().slice(0, 10);

/** What the example's page says about one submission. */
async function shown(participant, externalId) {
  const page = expect(await participant.go(PROGRAM), 200, "the program's page");
  const found = new RegExp(`<section data-entry="${externalId}" data-status="(\\w+)" data-round="(\\d+)" data-approved="(\\d*)" data-closed="(\\w+)"`).exec(page);
  return found && { status: found[1], round: Number(found[2]), approved: found[3] === "" ? null : Number(found[3]), closed: found[4] === "yes", page };
}

async function main() {
  for (const url of [PARALLAX, PROGRAM]) assert(!(await answers(url)), `something already listens at ${url}`);

  const server = join(temp, basename(BINARY));
  copyFileSync(BINARY, server);
  const proofDir = join(temp, "proof");
  psql("postgres", `CREATE DATABASE ${database}`);
  created = true;
  const env = { DATABASE_URL: databaseUrl, BIND: new URL(PARALLAX).host, PUBLIC_URL: PARALLAX, PARALLAX_AUTH: "mock", PARALLAX_LOCAL_WEBHOOKS: "1", PARALLAX_PROOF_DIR: proofDir };
  run(server, ["migrate"], { env: environment(env) });
  psql(database, run(process.execPath, [SEED, proofDir]));
  step(`made database ${database}, migrated and seeded it`);
  await serve("parallax-server", `${PARALLAX}/healthz`, start(server, ["serve"], env));
  step(`parallax-server runs at ${PARALLAX}`);

  // The program's lead sets it up in the dashboard API.
  const rev = await signIn("rev");
  const games = "/api/programs/games";
  const { disconnected } = await write(rev, `${games}/developers/addresses`, { addresses: [`${PROGRAM}/callback`] });
  assert.equal(disconnected, 4, "a new return address ends the seeded connections");
  const { client_secret } = await write(rev, `${games}/developers/secret`, {});
  const { key } = await write(rev, `${games}/developers/keys`, { name: "server" });
  const webhook = await write(rev, `${games}/developers/webhooks`, { url: `${PROGRAM}/parallax` });
  const settings = await read(rev, `${games}/settings`);
  await write(rev, `${games}/settings`, { ...settings, checks_off: [], second_look: true, second_look_one_in: 1 });
  step("lead set the return address and made a client secret, a key and a webhook; every approval needs a second look");

  const program = start(process.execPath, [join(HERE, "server.mjs")], {
    PARALLAX_URL: PARALLAX, CLIENT_ID: "games", CLIENT_SECRET: client_secret, PROGRAM_KEY: key,
    WEBHOOK_SECRET: webhook.secret, PORT: new URL(PROGRAM).port,
  });
  await serve("the example program", PROGRAM, program);
  await write(rev, `${games}/developers/webhooks/test`, { id: webhook.id });
  step(`example program runs at ${PROGRAM}; lead pressed Test on the webhook`);

  // The participant. Their profile is private, so everything the program reads comes from their consent.
  const ada = await signIn("ada");
  const appCsrf = (await read(ada, "/api/app/me")).csrf;
  const profile = await ada.go("/settings/profile", { form: { csrf: appCsrf, username: "ada", display_name: "Ada", timezone: "Europe/Berlin" } });
  assert(profile.status < 400, `saving the profile: ${profile.status}`);
  expect(await api(key, "/api/v1/users/ada/stats"), 404, "stats of a private profile before consent");
  const entryBody = (participant) => ({
    external_id: "before-consent", participant, title: "Orbit", description: "A made-up game.", repo_url: "https://github.com/ada/orbit",
    demo_url: "https://example.test/demo", projects: ["ada/orbit"], from: day(12), to: day(6),
  });
  assert.equal(expect(await api(key, "/api/v1/program/submissions", entryBody("ada")), 403, "sending before consent").code, "not_connected");
  step("before consent the program reads nothing about the participant and cannot send for them");

  const toConsent = await ada.go(`${PROGRAM}/connect`);
  assert(toConsent.location.startsWith(`${PARALLAX}/oauth/authorize?`), "Connect sends to the consent page");
  const consent = expect(await ada.go(toConsent.location), 200, "the consent page");
  assert(consent.includes("Summer Games"), "the consent page names the program");
  const consentForm = hidden(consent.slice(consent.indexOf('action="/oauth/authorize"')));
  const back = expect(await ada.go("/oauth/authorize", { form: { ...consentForm, decision: "authorize" } }), 200, "Authorize");
  const callback = unescape(/<meta http-equiv="refresh" content="0;url=([^"]+)"/.exec(back)[1]);
  const forged = new URL(callback);
  forged.searchParams.set("state", "somebody-else");
  expect(await ada.go(forged.href), 400, "a callback with another state");
  const home = await ada.follow(callback);
  assert(home.text.includes("Connected as ada."), home.text.slice(0, 500));
  step("participant connected through the consent page (state and PKCE); a callback with another state was refused");

  const [from, to] = [day(13), day(1)];
  const page = expect(await ada.go(`${PROGRAM}/?from=${from}&to=${to}`), 200, "hours");
  const total = Number(/data-total="(\d+)"/.exec(page)[1]);
  const projects = Object.fromEntries([...page.matchAll(/data-project="([^"]+)" data-secs="(\d+)"/g)].map((m) => [unescape(m[1]), Number(m[2])]));
  const stats = expect(await api(key, `/api/v1/users/ada/stats?start_date=${from}&end_date=${nextDay(to)}&features=projects`), 200, "stats").data;
  assert(total > 0, "there is counted time");
  assert.equal(stats.total_seconds, total, "stats and authenticated/hours");
  assert.deepEqual(Object.fromEntries(stats.projects.map((p) => [p.name, p.total_seconds])), projects, "stats and authenticated/projects");
  step(`program read ${total} counted seconds; authenticated/hours, authenticated/projects and users/{id}/stats agree`);

  const send = async (externalId, first, last, demo = "https://example.test/demo", again = false) => {
    const form = hidden(expect(await ada.go(`${PROGRAM}/?from=${from}&to=${to}${again ? `&again=${externalId}` : ""}`), 200, "the form"));
    const body = [["csrf", form.csrf], ["external_id", externalId ?? form.external_id], ["title", "Orbit <script>"],
      ["description", "A made-up game."], ["repo_url", "https://github.com/ada/orbit"], ["demo_url", demo],
      ["projects", "ada/orbit"], ["from", first], ["to", last]];
    expect(await ada.go(`${PROGRAM}/submit`, { form: body }), 303, "sending the form");
    return externalId ?? form.external_id;
  };
  const one = await send(null, day(12), day(6));
  await send(one, day(12), day(6));
  const list = async () => expect(await api(key, "/api/v1/program/submissions"), 200, "the list").submissions;
  let sent = await list();
  assert.equal(sent.length, 1, "a repeat makes nothing new");
  assert.equal(sent[0].round, 1);
  assert.match(program.log, /submission \d+ repeated/);
  const first = sent[0];
  const card = await shown(ada, one);
  assert.equal(card.status, "waiting");
  assert(card.page.includes("Orbit &#60;script&#62;") && !card.page.includes("<script>"), "typed text is escaped");
  step(`submission ${first.id} sent with ${first.claimed_secs} seconds; sending the same form again made nothing new`);

  const kim = await signIn("kim");
  await readGuidelines(kim);
  const workspace = (person) => read(person, `${games}/submissions/${first.id}`);
  assert.equal((await write(kim, `${games}/next`, {})).id, first.id);
  let seen = await workspace(kim);
  assert(seen.connected && seen.stretches.length > 0 && seen.claim.mine, "the workspace shows the evidence");
  const cut = { start_ms: seen.stretches[0].start_ms, end_ms: seen.stretches[0].start_ms + 600_000, reason: "time_not_shown" };
  const held = await write(kim, `${games}/submissions/${first.id}/decision`, {
    outcome: "approved", answers: { f1: true }, cuts: [cut], reasons: ["time_not_shown"], message: "Ten minutes are left out.", note: "PRIVATE-NOTE", version: seen.version,
  });
  assert.equal(held.status, "second_look");
  assert.equal((await list())[0].status, "waiting", "a held opinion reads as waiting");
  seen = await workspace(kim);
  await write(kim, `${games}/submissions/${first.id}/second`, { agree: true, version: seen.version }, 403);
  seen = await workspace(rev);
  await write(rev, `${games}/submissions/${first.id}/claim`, {});
  await write(rev, `${games}/submissions/${first.id}/second`, { agree: true, version: seen.version });
  const decided = (await list())[0];
  assert.equal(decided.status, "approved");
  assert.equal(decided.approved_secs, first.claimed_secs - 600);
  assert(!/PRIVATE-NOTE|"kim"|"rev"/.test(JSON.stringify(decided)), "no notes or reviewer names for the program");
  step(`reviewer claimed, cut 10 minutes and approved ${decided.approved_secs}s; held, then confirmed by a second reviewer`);

  // Webhooks go out on the server's 15 second tick.
  const line = await until("the signed webhook", () => new RegExp(`webhook (\\d+) submission\\.decided accepted for submission ${first.id}`).exec(program.log));
  await until("the test webhook", () => /webhook \d+ webhook\.test accepted/.test(program.log));
  assert.deepEqual(await shown(ada, one).then((c) => [c.status, c.approved]), ["approved", decided.approved_secs]);
  step(`signed webhook ${line[1]} arrived, was verified and stored (the test webhook too)`);
  await write(rev, `${games}/developers/deliveries/resend`, { id: Number(line[1]) });

  const event = JSON.stringify({ event: "submission.decided", created_at: new Date().toISOString(), data: { ...decided, status: "rejected", updated_ms: decided.updated_ms + 1 } });
  const post = async (body, signedBody, age) => {
    const timestamp = String(Math.floor(Date.now() / 1000) - age);
    const signature = "v1=" + createHmac("sha256", webhook.secret).update(`${timestamp}.${signedBody}`).digest("hex");
    const res = await fetch(`${PROGRAM}/parallax`, {
      method: "POST", body,
      headers: { "parallax-timestamp": timestamp, "parallax-signature": signature, "parallax-delivery": "999999" },
    });
    return res.status;
  };
  assert.equal(await post(event, event.replace("rejected", "approved"), 0), 401, "a changed body");
  assert.equal(await post(event, event, 600), 401, "an old timestamp");
  assert.equal((await shown(ada, one)).status, "approved", "nothing was taken from them");
  step("the program refused a changed webhook and a ten minute old one");

  // Another program sees nothing of this one.
  const pat = await signIn("pat");
  for (const path of ["queue", `submissions/${first.id}`, "developers", "team", "settings"]) await read(pat, `${games}/${path}`, 404);
  await write(pat, `${games}/next`, {}, 404);
  await read(pat, `/api/programs/tools/submissions/${first.id}`, 404);
  assert.equal((await read(pat, "/api/programs/tools/queue")).rows.length, 0);
  const other = (await write(pat, "/api/programs/tools/developers/keys", { name: "server" })).key;
  assert.deepEqual(expect(await api(other, "/api/v1/program/submissions"), 200, "their list").submissions, []);
  expect(await api(other, `/api/v1/program/submissions/${first.id}`), 404, "their read");
  expect(await api(other, `/api/v1/program/submissions/${first.id}/appeal`, { text: "x" }), 404, "their appeal");
  expect(await api(other, `/api/v1/program/submissions/${first.id}/withdraw`, {}), 404, "their withdraw");
  assert.equal((await read(pat, "/api/programs/tools/developers")).webhooks.length, 0);
  step("another program's lead and key get 404 or empty lists: queue, submission, settings, webhooks");

  // Appeal, answered by someone who took no part.
  const appealForm = hidden((await shown(ada, one)).page.split(`data-entry="${one}"`)[1]);
  expect(await ada.go(`${PROGRAM}/appeal`, { form: { ...appealForm, text: "Those ten minutes were work." } }), 303, "the appeal");
  assert((await list())[0].appeal, "the appeal is in");
  expect(await ada.go(`${PROGRAM}/appeal`, { form: { ...appealForm, text: "Again." } }), 409, "a second appeal");
  seen = await workspace(kim);
  const full = { outcome: "approved", answers: { f1: true }, cuts: [], reasons: [], message: "You are right.", version: seen.version };
  await write(kim, `${games}/submissions/${first.id}/decision`, full, 403);
  const boss = await signIn("boss");
  await read(boss, `${games}/queue`, 404);
  const invite = new URL((await write(rev, `${games}/team/invite`, { role: "reviewer" })).url).pathname.split("/").at(-1);
  await write(boss, `/api/programs/invites/${invite}`, {});
  await readGuidelines(boss);
  assert.equal((await write(boss, `${games}/next`, { show: "appeal" })).id, first.id);
  seen = await workspace(boss);
  await write(boss, `${games}/submissions/${first.id}/decision`, { ...full, version: seen.version });
  const answered = (await list())[0];
  assert.equal(answered.approved_secs, first.claimed_secs);
  assert(answered.appeal.answered_ms);
  const own = await read(ada, "/api/app/apps/reviews");
  assert(!/PRIVATE-NOTE|"kim"|"rev"|"boss"/.test(JSON.stringify(own)), "no notes or reviewer names for the participant");
  step("appeal passed on; those who decided could not answer it, an invited third reviewer approved it in full");

  const two = await send(null, day(5), day(1));
  const second = (await list()).find((s) => s.external_id === two);
  assert.equal((await write(kim, `${games}/next`, {})).id, second.id);
  seen = await read(kim, `${games}/submissions/${second.id}`);
  await write(kim, `${games}/submissions/${second.id}/decision`, {
    outcome: "changes", reasons: ["demo_missing"], message: "The demo does not open.", version: seen.version,
  });
  assert.equal((await list()).find((s) => s.id === second.id).status, "changes");
  await send(two, day(5), day(1), "https://example.test/fixed", true);
  const round = (await list()).find((s) => s.id === second.id);
  assert.deepEqual([round.status, round.round, round.demo_url], ["waiting", 2, "https://example.test/fixed"]);
  step(`submission ${second.id}: changes asked, sent again as round 2`);

  // The participant removes the program.
  const app = (await read(ada, "/api/app/apps")).find((a) => a.app === "Summer Games");
  expect(await ada.go("/api/app/apps/disconnect", { json: { id: app.id, csrf: appCsrf } }), 200, "removing the app");
  assert((await ada.go(PROGRAM)).text.includes("not connected any more"), "the token no longer reads");
  expect(await api(key, "/api/v1/users/ada/stats"), 404, "stats after removal");
  assert.equal(expect(await api(key, "/api/v1/program/submissions", entryBody("ada")), 403, "sending after removal").code, "not_connected");
  seen = await read(kim, `${games}/submissions/${second.id}`);
  assert(!seen.connected && !seen.days.length && !seen.stretches.length && !seen.commits.length && !seen.checks.length, "evidence is closed");
  await write(kim, `${games}/submissions/${second.id}/decision`, { outcome: "approved", version: seen.version }, 409);
  step("participant removed the program: token and key read nothing, evidence is closed, approving is refused");

  await until("submission.closed", () => program.log.includes(`submission.closed accepted for submission ${second.id}`));
  await until("the repeated delivery", () => program.log.includes(`webhook ${line[1]} repeated, ignored`));
  await until("the other decisions", () => program.log.match(new RegExp("submission\\.decided accepted", "g")).length >= 3);
  // The sessions lost their token, so look at what the program stored by connecting once more.
  const reconnect = expect(await ada.go((await ada.go(`${PROGRAM}/connect`)).location), 200, "consent again");
  const again = expect(await ada.go("/oauth/authorize", { form: { ...hidden(reconnect.slice(reconnect.indexOf('action="/oauth/authorize"'))), decision: "authorize" } }), 200, "Authorize");
  await ada.follow(unescape(/content="0;url=([^"]+)"/.exec(again)[1]));
  const [last, open] = [await shown(ada, one), await shown(ada, two)];
  assert.deepEqual([last.status, last.approved], ["approved", first.claimed_secs]);
  assert.deepEqual([open.status, open.round, open.closed], ["waiting", 2, true]);
  step("submission.closed and the later decisions arrived; the repeated delivery was dropped");

  const all = children.map((c) => c.log).join("");
  for (const secret of [client_secret, key, webhook.secret]) assert(!all.includes(secret), "a secret is in a log");
  assert(!(await ada.go(PROGRAM)).text.includes("app_"), "no token on the page");
  step("no secret or token in the logs or on the page");
}

const giveUp = setTimeout(async () => {
  console.error("FAILED: took longer than three minutes");
  await cleanUp();
  process.exit(1);
}, 180_000);
for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => cleanUp().then(() => process.exit(130)));

try {
  await main();
  console.log(`PASSED in ${((Date.now() - started) / 1000).toFixed(1)}s`);
} catch (error) {
  console.error(`FAILED after step ${steps}: ${error.stack}`);
  for (const child of children) console.error(`--- ${basename(child.spawnargs.at(-1))} ---\n${child.log.slice(-3000)}`);
  process.exitCode = 1;
} finally {
  clearTimeout(giveUp);
  await cleanUp().catch((error) => {
    console.error(`cleaning up: ${error.message}`);
    process.exitCode = 1;
  });
}

// End to end: a new database, a real parallax-server with the built desk behind it, and people clicking through the
// desk in a headless browser at the server's address.
// bun run build, then: node e2e/desk.mjs --db <Postgres URL> --server <parallax-server binary> [--psql <command>] [--browser <path>] [--desk <folder>]
// The same can come from DATABASE_URL, PARALLAX_SERVER, PSQL and BROWSER_PATH. --psql is for a psql that is not on this
// computer's path, such as "docker exec -i <container> psql -U postgres"; it is then given the database's name only.
// --browser is a Chrome or Edge, --desk another copy of the standalone folder, to try a packaged one. Needs no package: it drives the browser over its own debugging socket.
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { createHmac, randomBytes } from "node:crypto";
import { copyFileSync, existsSync, mkdtempSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { createServer as createSocket } from "node:net";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const options = { db: { type: "string" }, server: { type: "string" }, psql: { type: "string" }, browser: { type: "string" }, desk: { type: "string" } };
const { values: args } = parseArgs({ options });
const DB_URL = args.db ?? process.env.DATABASE_URL;
const BINARY = args.server ?? process.env.PARALLAX_SERVER;
const PSQL = args.psql ?? process.env.PSQL;
const BROWSER = args.browser ?? process.env.BROWSER_PATH ?? [
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "/usr/bin/chromium", "/usr/bin/chromium-browser", "/usr/bin/google-chrome", "/usr/bin/microsoft-edge",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
].find((path) => existsSync(path));
const HERE = dirname(fileURLToPath(import.meta.url));
const DESK = args.desk ?? join(HERE, "../.next/standalone");
const SEEDS = join(HERE, "../../tracker/crates/server/tests/seed");
if (!DB_URL || !BINARY || !BROWSER) {
  console.error("usage: node e2e/desk.mjs --db <Postgres URL> --server <parallax-server> [--psql <command>] [--browser <Chrome or Edge>]");
  process.exit(2);
}
if (!existsSync(join(DESK, "server.js"))) {
  console.error("Build the desk first: bun run build");
  process.exit(2);
}

const database = `parallax_desk_${randomBytes(4).toString("hex")}`;
const temp = mkdtempSync(join(tmpdir(), "parallax-desk-"));
const started = Date.now();
const children = [];
const hooks = [];
let created = false;
let receiver;
let browser;
let steps = 0;
const step = (text) => console.log(`${String(++steps).padStart(2)}. [${((Date.now() - started) / 1000).toFixed(1).padStart(5)}s] ${text}`);
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const quote = JSON.stringify;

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
  const clean = Object.entries(process.env).filter(([k]) => !/^(PARALLAX_|HCA_|REVIEW_)|^(DATABASE_URL|PUBLIC_URL|BIND|PORT|HOSTNAME)$/.test(k));
  return { ...Object.fromEntries(clean), ...extra };
}
function start(command, argv, env, cwd = temp) {
  const child = spawn(command, argv, { env: environment(env), cwd });
  child.log = "";
  const keep = (chunk) => (child.log += chunk);
  child.stdout.on("data", keep);
  child.stderr.on("data", keep);
  child.done = new Promise((resolve) => child.on("close", resolve).on("error", resolve));
  children.push(child);
  return child;
}
async function until(what, check, seconds = 20) {
  const end = Date.now() + seconds * 1000;
  for (;;) {
    const found = await check();
    if (found) return found;
    if (Date.now() > end) throw new Error(`waited ${seconds}s for ${what}`);
    await sleep(100);
  }
}
async function serve(name, url, child) {
  await until(`${name} to start`, async () => {
    if (child.exitCode !== null) throw new Error(`${name} stopped:\n${child.log}`);
    return fetch(url).then(() => true, () => false);
  }, 60);
}
const freePort = () => new Promise((resolve, reject) => {
  const socket = createSocket().on("error", reject);
  socket.listen(0, "127.0.0.1", () => {
    const { port } = socket.address();
    socket.close(() => resolve(port));
  });
});

let cleaning;
function cleanUp() {
  return (cleaning ??= (async () => {
    await browser?.close();
    receiver?.close();
    receiver?.closeAllConnections();
    for (const child of children) child.kill();
    await Promise.all(children.map((child) => child.done));
    try {
      if (created) psql("postgres", `DROP DATABASE IF EXISTS ${database} WITH (FORCE)`);
    } finally {
      // The browser can hold its profile for a moment after it has stopped.
      try {
        rmSync(temp, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
      } catch {
        console.error(`could not remove ${temp}`);
      }
    }
  })());
}

// ---- the browser ----

/** A headless browser and the problems its pages reported. */
async function openBrowser() {
  const child = start(BROWSER, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${join(temp, "browser")}`,
    "--no-first-run", "--no-default-browser-check", "about:blank"], {});
  const address = await until("the browser", () => /DevTools listening on (ws:\S+)/.exec(child.log)?.[1], 40);
  const socket = new WebSocket(address);
  await new Promise((resolve, reject) => {
    socket.addEventListener("open", resolve);
    socket.addEventListener("error", reject);
  });
  let last = 0;
  const waiting = new Map();
  const sessions = new Map();
  const problems = [];
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    if (message.id) return waiting.get(message.id)?.(message);
    const who = sessions.get(message.sessionId);
    const p = message.params;
    if (message.method === "Runtime.exceptionThrown") problems.push(`${who}: ${p.exceptionDetails.exception?.description}`);
    // A page that is not there, or not the reader's, answers 404; the browser notes that too.
    if (message.method === "Log.entryAdded" && p.entry.level === "error" && !p.entry.text.includes("status of 404"))
      problems.push(`${who}: ${p.entry.text} ${p.entry.url ?? ""}`);
    if (message.method === "Runtime.consoleAPICalled" && p.type === "error")
      problems.push(`${who}: ${p.args.map((a) => a.value ?? a.description).join(" ")}`);
  });
  const send = (method, params = {}, sessionId) => new Promise((resolve, reject) => {
    const id = ++last;
    waiting.set(id, (m) => {
      waiting.delete(id);
      m.error ? reject(new Error(`${method}: ${m.error.message}`)) : resolve(m.result);
    });
    socket.send(JSON.stringify({ id, method, params, sessionId }));
  });
  return {
    send, sessions, problems,
    async close() {
      send("Browser.close").catch(() => {});
      await Promise.race([child.done, sleep(5000)]);
      socket.close();
    },
  };
}

/** Runs in every page. Finds what a person would press or type into by its words. */
const HELPERS = `
  document.addEventListener("securitypolicyviolation", (e) => console.error("CSP violation " + e.violatedDirective + " " + e.blockedURI));
  window.press = (text) => {
    const all = [...document.querySelectorAll("button, summary, a, [role=tab]")].filter((e) => e.checkVisibility());
    const found = all.find((e) => e.textContent.trim() === text) || all.find((e) => e.textContent.trim().startsWith(text));
    if (!found || found.disabled) return false;
    found.click();
    return true;
  };
  window.put = (e, value) => {
    if (!e) return false;
    Object.getOwnPropertyDescriptor(Object.getPrototypeOf(e), "value").set.call(e, value);
    e.dispatchEvent(new Event(e.tagName === "SELECT" ? "change" : "input", { bubbles: true }));
    return true;
  };
  window.labelled = (text) => {
    const label = [...document.querySelectorAll("label")].find((l) => l.checkVisibility() && l.textContent.trim().startsWith(text));
    return label && (label.querySelector("input, textarea, select") || document.getElementById(label.htmlFor));
  };`;

/** One person with their own cookies, at the server's address. */
async function person(name, base) {
  const { browserContextId } = await browser.send("Target.createBrowserContext");
  const { targetId } = await browser.send("Target.createTarget", { url: "about:blank", browserContextId });
  const { sessionId } = await browser.send("Target.attachToTarget", { targetId, flatten: true });
  browser.sessions.set(sessionId, name);
  const send = (method, params) => browser.send(method, params, sessionId);
  for (const domain of ["Page", "Runtime", "Log"]) await send(`${domain}.enable`);
  await send("Page.addScriptToEvaluateOnNewDocument", { source: HELPERS });
  await send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });

  const js = async (code) => {
    const out = await send("Runtime.evaluate", { expression: code, returnByValue: true, awaitPromise: true });
    if (out.exceptionDetails) throw new Error(`${code}: ${out.exceptionDetails.exception?.description}`);
    return out.result.value;
  };
  const text = () => js("document.body.innerText");
  const wait = async (what, code) => {
    try {
      // The page can be on its way to another one; then there is nothing to ask yet.
      return await until(what, () => js(code).catch(() => null));
    } catch (error) {
      throw new Error(`${name}: ${error.message}. At ${await js("location.href")}:\n${(await text()).slice(0, 1500)}`);
    }
  };
  const loaded = () => wait("the page to load", "document.readyState === 'complete'");
  const self = {
    js, text, wait,
    has: (words) => wait(`the words ${words}`, `document.body.innerText.includes(${quote(words)})`),
    async go(path) {
      await send("Page.navigate", { url: new URL(path, base).href });
      await sleep(150);
      await loaded();
      // Buttons do nothing before the page's script has taken them over.
      await sleep(300);
    },
    async click(words) {
      await wait(`the button ${words}`, `press(${quote(words)})`);
      await sleep(300);
    },
    async type(selector, value) {
      await wait(`the field ${selector}`, `put([...document.querySelectorAll(${quote(selector)})].find((e) => e.checkVisibility()), ${quote(value)})`);
    },
    async label(words, value) {
      await wait(`the field ${words}`, value === undefined ? `!!labelled(${quote(words)})?.click() || !!labelled(${quote(words)})` : `put(labelled(${quote(words)}), ${quote(value)})`);
      await sleep(100);
    },
    /** Signs in through the test sign-in page and lands on `path`. */
    async signIn(path) {
      await self.go(`/auth/login?next=${encodeURIComponent(path)}`);
      await wait("the test sign-in page", "location.pathname.startsWith('/mock-auth')");
      await js(`(() => {
        const form = [...document.querySelectorAll("form")].at(-1);
        put(form.querySelector("[name=name]"), ${quote(name)});
        put(form.querySelector("[name=email]"), ${quote(`${name}@demo.test`)});
        (form.querySelector("button[value=approve]") || form.querySelector("button")).click();
      })()`);
      await wait(`to be back at ${path}`, `location.pathname === ${quote(path)} && document.readyState === "complete"`);
      await sleep(300);
    },
    /** Presses a verdict and sends it without waiting out the seconds to take it back. */
    async send(verdict, said) {
      await self.click(verdict);
      await self.click("Send now");
      await self.has(said);
    },
  };
  return self;
}

// ---- the walk ----

async function main() {
  const [serverPort, deskPort, hookPort] = [await freePort(), await freePort(), await freePort()];
  const base = `http://127.0.0.1:${serverPort}`;

  const server = join(temp, basename(BINARY));
  copyFileSync(BINARY, server);
  const proofDir = join(temp, "proof");
  psql("postgres", `CREATE DATABASE ${database}`);
  created = true;
  const env = {
    DATABASE_URL: Object.assign(new URL(DB_URL), { pathname: `/${database}` }).href, BIND: `127.0.0.1:${serverPort}`, PUBLIC_URL: base,
    PARALLAX_AUTH: "mock", PARALLAX_LOCAL_WEBHOOKS: "1", PARALLAX_PROOF_DIR: proofDir, PARALLAX_REVIEW_APP: `http://127.0.0.1:${deskPort}`,
  };
  run(server, ["migrate"], { env: environment(env) });
  psql(database, run(process.execPath, [join(SEEDS, "review_demo.mjs"), proofDir]));
  const programKey = (slug) => run(server, ["program", "key", slug], { env: environment(env) }).split(/\s+/).find((w) => w.startsWith("kp_"));
  const [games, tools] = [programKey("games"), programKey("tools")];
  step(`made database ${database}, migrated and seeded it`);

  await serve("parallax-server", `${base}/healthz`, start(server, ["serve"], env));
  await serve("the desk", `http://127.0.0.1:${deskPort}/review`,
    start(process.execPath, ["server.js"], { PORT: String(deskPort), HOSTNAME: "127.0.0.1", PARALLAX_SERVER_URL: base }, DESK));
  receiver = createServer((req, res) => {
    const chunks = [];
    req.on("data", (chunk) => chunks.push(chunk));
    req.on("end", () => {
      hooks.push({ headers: req.headers, body: Buffer.concat(chunks).toString() });
      res.end("ok");
    });
  });
  await new Promise((resolve) => receiver.listen(hookPort, "127.0.0.1", resolve));
  browser = await openBrowser();
  step(`server at ${base} with the desk behind it, a webhook receiver and a browser are up`);

  const api = async (path, body, key = games) => {
    const res = await fetch(base + path, {
      method: body ? "POST" : "GET", body: body && quote(body),
      headers: { authorization: `Bearer ${key}`, ...(body && { "content-type": "application/json" }) },
    });
    return { status: res.status, data: await res.json() };
  };
  run(process.execPath, [join(SEEDS, "review_send.mjs"), base, games, tools]);
  const listed = async (key) => (await api("/api/v1/program/submissions", undefined, key)).data.submissions;
  const sent = await listed(games);
  assert.equal(sent.length, 4, "four submissions reached Summer Games");
  const id = (who) => sent.find((s) => s.external_id === `demo-${who}`).id;
  const [ada, bo] = [id("ada"), id("bo")];
  const out = async (submission) => (await api(`/api/v1/program/submissions/${submission}`)).data;
  step("the two programs sent their demo projects in by API");

  // The lead: a webhook, and a second look for every approval.
  const rev = await person("rev", base);
  await rev.signIn("/review/games/developers");
  await rev.label("New webhook address", `http://127.0.0.1:${hookPort}/games`);
  await rev.click("Add webhook");
  const secret = await rev.wait("the webhook secret", "document.querySelector('.rv-once code')?.textContent.startsWith('whsec_') && document.querySelector('.rv-once code').textContent");
  await rev.click("I have it");
  await rev.go("/review/games/settings");
  await rev.label("One in", "1");
  await rev.click("Save settings");
  await rev.has("Saved.");
  step("the lead added a webhook and asked for a second look at every approval");

  /** The delivery about one submission, with its signature checked over the raw bytes. */
  const delivery = async (event, submission, nth = 1) => {
    const found = await until(`webhook ${event} for ${submission}`, () =>
      hooks.filter((h) => { const b = JSON.parse(h.body); return b.event === event && b.data.id === submission; })[nth - 1], 30);
    const signed = createHmac("sha256", secret).update(`${found.headers["parallax-timestamp"]}.${found.body}`).digest("hex");
    assert.equal(found.headers["parallax-signature"], `v1=${signed}`, "the webhook's signature");
    return JSON.parse(found.body).data;
  };

  // First pass with a cut.
  const kim = await person("kim", base);
  await kim.signIn("/review/games/guidelines");
  await kim.click("I have read this");
  await kim.has("You have read this version");
  await kim.go("/review/games");
  await kim.click("Review next");
  await kim.wait("the oldest submission", `location.pathname === "/review/games/s/${ada}"`);
  await kim.has("You are reviewing");
  await kim.wait("a stretch to leave out", "document.querySelector('.dk-stretch button') && (document.querySelector('.dk-stretch button').click(), true)");
  await kim.type(".dk-stretch select", "time_not_shown");
  await kim.label("Does the demo run?");
  await kim.label("What did you check?", "PRIVATE-ANSWER");
  await kim.label("Message to the participant", "One stretch is left out.");
  await kim.label("Internal note", "PRIVATE-NOTE");
  await kim.send("Approve", "Approval sent.");
  assert.equal((await out(ada)).status, "waiting", "the program sees no decision before the second look");
  step("first pass: a reviewer left out a stretch and approved; the program still sees it waiting");

  const lou = await person("lou", base);
  await lou.signIn("/review/games/spot-check");
  await lou.click("Review next");
  await lou.wait("the same submission", `location.pathname === "/review/games/s/${ada}"`);
  await lou.has("First pass");
  await lou.send("Confirm", "Confirmed. The decision is out.");
  const approved = await delivery("submission.decided", ada);
  assert.equal(approved.status, "approved");
  assert(approved.approved_secs > 0 && approved.approved_secs < approved.claimed_secs, "approved less than claimed");
  assert.equal((await out(ada)).approved_secs, approved.approved_secs);
  step(`second look confirmed; a signed webhook said ${approved.approved_secs} of ${approved.claimed_secs} seconds`);

  // A ban: proposed by one person, confirmed by a lead.
  await kim.go("/review/games");
  await kim.click("Review next");
  await kim.wait("the next submission", `location.pathname === "/review/games/s/${bo}"`);
  await kim.has("You are reviewing");
  await kim.click("Propose ban");
  await kim.label("Message to the participant", "Most of this time looks automated.");
  await kim.label("Internal note", "PRIVATE-BAN-NOTE");
  await kim.send("Propose ban", "Ban proposed. A lead decides it.");
  assert.equal((await out(bo)).status, "waiting", "the program is not told of a proposal");
  await lou.go(`/review/games/s/${bo}`);
  await lou.has("Proposed ban");
  await lou.type(".dk-panel textarea", "Agreed.");
  await lou.send("Confirm ban", "Ban confirmed.");
  assert.equal((await delivery("submission.decided", bo)).status, "rejected");
  const refused = await api("/api/v1/program/submissions", {
    external_id: "after-the-ban", participant: "bo", title: "Tide", description: "A made-up project.", repo_url: "https://github.com/bo/tide",
    demo_url: "https://example.test/demo", projects: ["bo/tide"], from: new Date(Date.now() - 13 * 86_400_000).toISOString().slice(0, 10),
    to: new Date(Date.now() - 86_400_000).toISOString().slice(0, 10),
  });
  assert.equal(refused.status, 403);
  assert.equal(refused.data.code, "banned");
  step("a ban was proposed and confirmed; the program's next send for that person got 403 banned");

  // An appeal, answered by somebody who did not decide.
  const appeal = await api(`/api/v1/program/submissions/${ada}/appeal`, { text: "Those minutes were work." });
  assert.equal(appeal.status, 200, quote(appeal.data));
  await rev.go("/review/games/appeals");
  await rev.click("Review next");
  await rev.wait("the appeal", `location.pathname === "/review/games/s/${ada}"`);
  await rev.has("Answering an appeal");
  await rev.label("Does the demo run?");
  await rev.label("Message to the participant", "You are right.");
  await rev.send("Approve", "Approval sent.");
  const answered = await delivery("submission.decided", ada, 2);
  assert(answered.approved_secs > approved.approved_secs, "the appeal gave hours back");
  assert((await out(ada)).appeal.answered_ms, "the appeal is answered");
  step("the appeal was answered by another person, with a second signed webhook");

  const told = quote([hooks.map((h) => h.body), await listed(games)]);
  for (const word of ["PRIVATE-", "fraud"]) assert(!told.includes(word), `the program was told ${word}`);

  // Another program's lead.
  const pat = await person("pat", base);
  await pat.signIn("/review/tools");
  await pat.has("orbit");
  const [own] = await listed(tools);
  for (const path of ["", `/s/${ada}`, `/s/${bo}`, "/reviewed", "/log", "/stats", "/audit", "/team", "/bans", "/developers", "/search?q=orbit"]) {
    await pat.go(`/review/games${path}`);
    const page = await pat.js("document.documentElement.textContent");
    assert(!/orbit|tide|PRIVATE-/.test(page), `games${path} showed another program's records`);
    if (!path.startsWith("/search")) await pat.has("This page is not there, or it is not yours to see");
  }
  for (const submission of [ada, bo]) {
    await pat.go(`/review/tools/s/${submission}`);
    await pat.has("This page is not there, or it is not yours to see");
  }
  await pat.go(`/review/tools/s/${own.id}`);
  await pat.has("orbit");
  step("a member of the other program got not-found for this program's pages and submission ids");

  assert.deepEqual(browser.problems, [], "errors in the pages");
  step("no page errors and no content security policy violations");
}

const stop = () => cleanUp().finally(() => process.exit(1));
process.on("SIGINT", stop).on("SIGTERM", stop);
try {
  await main();
  console.log(`passed in ${((Date.now() - started) / 1000).toFixed(1)}s`);
} catch (error) {
  console.error(error);
  for (const child of children.slice(0, 2)) console.error(child.log.split("\n").filter((l) => !l.includes(" INFO ")).slice(-30).join("\n"));
  process.exitCode = 1;
} finally {
  await cleanUp();
}

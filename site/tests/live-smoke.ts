import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { createServer, request } from "node:http";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { extname, join, resolve, sep } from "node:path";
import { chromium, type BrowserContext } from "playwright";

// Real HTTP + PostgreSQL + Chromium, using synthetic records in a fresh throwaway
// database. This never connects to Hack Club Auth or records real bounty progress.
const adminUrl = process.env.PARALLAX_TEST_DATABASE_URL;
assert.ok(adminUrl, "PARALLAX_TEST_DATABASE_URL must point to a disposable PostgreSQL test cluster");
const serverBin = process.env.PARALLAX_TEST_SERVER_BIN;
const fixtureBin = process.env.PARALLAX_TEST_FIXTURE_BIN;
assert.ok(serverBin && fixtureBin, "Set PARALLAX_TEST_SERVER_BIN and PARALLAX_TEST_FIXTURE_BIN to compiled binaries");
const database = "parallax_live_" + randomBytes(6).toString("hex");
const databaseUrl = new URL(adminUrl);
databaseUrl.pathname = "/" + database;
const sql = (url: string, statement: string) => execFileSync("psql", [url, "-X", "-v", "ON_ERROR_STOP=1", "-q", "-c", statement], { stdio: ["ignore", "pipe", "pipe"] });
sql(adminUrl, `CREATE DATABASE ${database}`);
const temporary = await mkdtemp(join(tmpdir(), "parallax-live-"));
const root = resolve("dist");
const mime: Record<string, string> = { ".html": "text/html", ".js": "application/javascript", ".css": "text/css", ".json": "application/json", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".png": "image/png" };
const reserve = createServer();
await new Promise<void>((done) => reserve.listen(0, "127.0.0.1", done));
const backendAddress = reserve.address();
assert.ok(backendAddress && typeof backendAddress !== "string");
const backendPort = backendAddress.port;
await new Promise<void>((done) => reserve.close(() => done()));
const proxy = createServer(async (req, res) => {
  const path = new URL(req.url ?? "/", "http://localhost").pathname;
  if (/^\/(api|auth|mock-auth|settings|device|me|static|admin|review)(\/|$)/.test(path) || path.startsWith("/@")) {
    const upstream = request({ host: "127.0.0.1", port: backendPort, path: req.url, method: req.method, headers: req.headers }, (reply) => {
      res.writeHead(reply.statusCode ?? 502, reply.headers); reply.pipe(res);
    });
    upstream.on("error", () => { if (!res.headersSent) res.writeHead(502); res.end(); });
    req.pipe(upstream); return;
  }
  try {
    const name = decodeURIComponent(path) + (path.endsWith("/") ? "index.html" : "");
    const file = resolve(root, "." + name);
    if (!file.startsWith(root + sep)) { res.writeHead(403).end(); return; }
    const data = await readFile(file);
    res.writeHead(200, { "content-type": mime[extname(file)] ?? "application/octet-stream" }).end(data);
  } catch { res.writeHead(404).end(); }
});
await new Promise<void>((done) => proxy.listen(0, "127.0.0.1", done));
const address = proxy.address();
assert.ok(address && typeof address !== "string");
const origin = `http://127.0.0.1:${address.port}`;
const environment = { ...process.env, DATABASE_URL: databaseUrl.toString(), PUBLIC_URL: origin, BIND: `127.0.0.1:${backendPort}`, PARALLAX_AUTH: "mock", PARALLAX_SELF_DELETE: "1", PARALLAX_GITHUB_TOKEN: "", PARALLAX_DOWNLOADS: "" };
const service = spawn(serverBin, ["serve"], { env: environment, stdio: ["ignore", "pipe", "pipe"] });
let serviceOutput = "";
for (const stream of [service.stdout, service.stderr]) stream.on("data", (chunk) => { serviceOutput = (serviceOutput + chunk.toString()).slice(-6000); });
let browser: Awaited<ReturnType<typeof chromium.launch>> | undefined;
try {
  for (let tries = 0; ; tries++) {
    try { if ((await fetch(origin + "/api/app/me")).status === 401) break; } catch { /* startup */ }
    assert.ok(tries < 100 && service.exitCode === null, "Server startup failed: " + serviceOutput);
    await new Promise((done) => setTimeout(done, 100));
  }
  browser = await chromium.launch({ headless: true, ...(process.env.PLAYWRIGHT_EXECUTABLE_PATH ? { executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH } : {}), args: ["--no-sandbox"] });
  const errors: string[] = [];
  const login = async (context: BrowserContext, name: string, email: string) => {
    const page = await context.newPage(); page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(origin + "/auth/login?next=/app/");
    await page.getByLabel("Name", { exact: true }).fill(name);
    await page.getByLabel("Email", { exact: true }).fill(email);
    await page.getByRole("button", { name: "Sign in", exact: true }).click();
    await page.waitForURL(origin + "/app/");
    return page;
  };
  const owner = await browser.newContext({ timezoneId: "UTC" });
  const reviewer = await browser.newContext({ timezoneId: "UTC" });
  const ownerPage = await login(owner, "Smoke Builder", "smoke@example.invalid");
  const reviewerPage = await login(reviewer, "Review Person", "review@example.invalid");
  const ownerMe = await (await owner.request.get(origin + "/api/app/me")).json();
  const reviewerMe = await (await reviewer.request.get(origin + "/api/app/me")).json();
  execFileSync(serverBin, ["grant", reviewerMe.user.username, "reviewer"], { env: environment, stdio: "pipe" });
  execFileSync(serverBin, ["program", "create", "smoke-program", "Synthetic test program"], { env: environment, stdio: "pipe" });
  const start = await (await owner.request.post(origin + "/api/v1/device/start", { data: { name: "Synthetic smoke device", os: "linux" } })).json();
  const approve = await owner.request.post(origin + "/device/approve", { headers: { origin }, form: { code: start.user_code, csrf: ownerMe.csrf } });
  assert.equal(approve.status(), 200, await approve.text());
  const paired = await (await owner.request.post(origin + "/api/v1/device/poll", { data: { poll_token: start.poll_token } })).json();
  assert.equal(paired.status, "approved");
  const fixtureDir = join(temporary, "fixture");
  execFileSync(fixtureBin, ["--output", fixtureDir, "--minutes", "5", "--devices", "1"], { stdio: "pipe" });
  const fixture = JSON.parse(await readFile(join(fixtureDir, "fixture.json"), "utf8"));
  const workload = JSON.parse(await readFile(join(fixtureDir, "workload.json"), "utf8"));
  // Send sealed JSON verbatim: parsing through JavaScript changes 1.0 to 1 and invalidates its hash.
  for (const batch of workload.sessions[0].requests) {
    const response = await owner.request.post(origin + batch.path, { headers: { authorization: `Bearer ${paired.token}`, "content-type": "application/json" }, data: await readFile(join(fixtureDir, batch.body_file), "utf8") });
    assert.equal(response.status(), 200, await response.text());
  }
  const dashboard = await (await owner.request.get(origin + "/api/app/dashboard")).json();
  assert.ok(dashboard.today.counted_s > 0 && dashboard.projects.length === 1);
  const project = dashboard.projects[0].name;
  assert.match(project, /^project:v1:[0-9a-f]{64}$/);
  await ownerPage.goto(origin + "/app/");
  await ownerPage.getByRole("heading", { name: "Your day, seen twice", exact: true }).waitFor();
  await ownerPage.getByText("Unknown · excluded", { exact: true }).waitFor();
  await ownerPage.goto(origin + "/app/project/?name=" + encodeURIComponent(project));
  await ownerPage.getByLabel("Readable project label (optional)", { exact: true }).fill("Synthetic Rocket");
  await ownerPage.getByLabel("GitHub repository URL (optional)", { exact: true }).fill("https://github.com/example/rocket");
  await ownerPage.getByRole("checkbox", { name: /Save these identifiers to my account/ }).check();
  await ownerPage.getByRole("button", { name: "Save project preferences", exact: true }).click();
  await ownerPage.getByText("Project identity and sharing preferences saved.", { exact: true }).waitFor();
  await ownerPage.goto(origin + "/app/evidence/?project=" + encodeURIComponent(project));
  const minute = (seconds: number) => new Date(seconds * 1000).toISOString().slice(0, 16);
  await ownerPage.getByLabel("From", { exact: true }).fill(minute(fixture.start - 60));
  await ownerPage.getByLabel("Until", { exact: true }).fill(minute(fixture.start + 330));
  await ownerPage.getByLabel("Reviewer username", { exact: true }).fill(reviewerMe.user.username);
  await ownerPage.getByLabel("Program slug", { exact: true }).fill("smoke-program");
  const previewResponse = ownerPage.waitForResponse((r) => r.url() === origin + "/api/app/evidence/preview" && r.request().method() === "POST");
  await ownerPage.getByRole("button", { name: "Preview exact evidence", exact: true }).click();
  const previewResult = await previewResponse;
  assert.equal(previewResult.status(), 200, await previewResult.text());
  await ownerPage.getByText("Snapshot digest", { exact: true }).waitFor();
  const list = await (await owner.request.get(origin + "/api/app/evidence")).json();
  const packetId = list.packets[0].id;
  assert.equal((await reviewer.request.get(origin + "/api/app/evidence/" + packetId)).status(), 404);
  const snapshot = (await (await owner.request.get(origin + "/api/app/evidence/" + packetId)).json()).packet;
  assert.equal(snapshot.snapshot.project_metadata.display_name, "Synthetic Rocket");
  assert.equal(await ownerPage.getByRole("button", { name: "Submit this snapshot", exact: true }).isEnabled(), false);
  await ownerPage.getByRole("checkbox", { name: /I reviewed this snapshot/ }).check();
  await ownerPage.getByRole("button", { name: "Submit this snapshot", exact: true }).click();
  await ownerPage.getByText("Submitted. Only the selected recipients", { exact: false }).waitFor();
  await reviewerPage.goto(origin + "/app/evidence/");
  await reviewerPage.getByRole("tab", { name: "Review inbox", exact: true }).click();
  await reviewerPage.getByRole("button").filter({ hasText: "Project " + project.slice(11, 23) }).click();
  await reviewerPage.getByLabel("Review decision", { exact: true }).selectOption("accepted");
  await reviewerPage.getByLabel("Supported hours (optional reduction)", { exact: true }).fill("0.01");
  await reviewerPage.getByLabel("Reason", { exact: true }).fill("Synthetic end-to-end test only; no real program acceptance.");
  await reviewerPage.getByRole("button", { name: "Record review", exact: true }).click();
  await reviewerPage.getByText("Review: accepted", { exact: true }).waitFor();
  const reviewed = (await (await owner.request.get(origin + "/api/app/evidence/" + packetId)).json()).packet;
  assert.equal(reviewed.snapshot_hash, snapshot.snapshot_hash);
  assert.equal(reviewed.decision.supported_seconds, 36);
  await ownerPage.getByRole("checkbox", { name: /Revoke future access/ }).check();
  await ownerPage.getByRole("button", { name: "Revoke recipient access", exact: true }).click();
  await ownerPage.getByText("Access revoked.", { exact: false }).waitFor();
  assert.equal((await reviewer.request.get(origin + "/api/app/evidence/" + packetId)).status(), 404);
  assert.deepEqual(errors, []);
  console.log(`Live smoke passed: mock OIDC login, device approval, ${fixture.events} sealed synthetic events, real dashboard, explicit project naming, private preview, scoped submission, independent reduced-time review and revocation against PostgreSQL.`);
} finally {
  await browser?.close();
  service.kill("SIGTERM");
  await new Promise<void>((done) => { if (service.exitCode !== null) done(); else service.once("exit", () => done()); });
  proxy.closeAllConnections();
  await new Promise<void>((done) => proxy.close(() => done()));
  sql(adminUrl, `DROP DATABASE ${database} WITH (FORCE)`);
  await rm(temporary, { recursive: true, force: true });
}

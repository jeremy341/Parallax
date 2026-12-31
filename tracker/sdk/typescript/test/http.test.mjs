import assert from "node:assert/strict";
import test from "node:test";
import { inspect } from "node:util";
import {
  AppClient, OAuthClient, ParallaxApiError, ParallaxError, ParallaxNetworkError, ParallaxRateLimitError,
  ParallaxTimeoutError, PersonalClient, ProgramClient, PublicClient,
} from "../dist/index.js";
import { serving } from "./fake.mjs";

const KEY = "kp_" + "k".repeat(43);
const TOKEN = "app_" + "t".repeat(43);
const submission = { external_id: "e", participant: 1, title: "t", description: "d", repo_url: "u", demo_url: "u",
  projects: ["p"], from: "2026-12-01", to: "2026-12-02" };

test("http is accepted for this computer only", () => {
  for (const baseUrl of ["https://parallax.example", "http://localhost:8787", "http://127.0.0.1:8787", "http://[::1]:8787"]) {
    assert.doesNotThrow(() => new PublicClient({ baseUrl }), baseUrl);
  }
  for (const baseUrl of ["http://parallax.example", "http://127.0.0.1.example.com", "http://localhost.example.com",
    "ftp://localhost", "https://u:p@parallax.example", "https://parallax.example?a=1", "nonsense"]) {
    assert.throws(() => new PublicClient({ baseUrl }), ParallaxError, baseUrl);
  }
});

test("a credential of the wrong kind or shape is refused without being repeated", () => {
  const baseUrl = "https://parallax.example";
  for (const make of [
    () => new ProgramClient({ baseUrl, key: "pat_secretvalue" }),
    () => new ProgramClient({ baseUrl, key: "kp_secretvalue\n" }),
    () => new AppClient({ baseUrl, token: "app_secret value" }),
    () => new PersonalClient({ baseUrl, token: undefined }),
    () => new OAuthClient({ baseUrl, clientId: "games", clientSecret: "pls_secretvalue\r\n" }),
  ]) {
    assert.throws(make, (e) => e instanceof ParallaxError && !e.message.includes("secretvalue"));
  }
});

test("printing a client shows no credential", () => {
  const baseUrl = "https://parallax.example";
  const clients = [new ProgramClient({ baseUrl, key: KEY }), new AppClient({ baseUrl, token: TOKEN }),
    new OAuthClient({ baseUrl, clientId: "games", clientSecret: "pls_hidden" })];
  const printed = inspect(clients, { depth: 10, showHidden: true }) + JSON.stringify(clients);
  for (const secret of [KEY, TOKEN, "pls_hidden"]) assert.ok(!printed.includes(secret));
});

test("429 carries Retry-After and nothing is sent twice", async (t) => {
  // crates/server/src/util.rs (AppError) and limits.rs: the body is {"error":"rate_limited"}.
  const server = await serving(t, () => ({ status: 429, json: { error: "rate_limited", code: "rate_limited" },
    headers: { "retry-after": "7" } }));
  const program = new ProgramClient({ baseUrl: server.baseUrl, key: KEY });
  for (const call of [() => program.submissions.send(submission), () => program.user("ada").stats()]) {
    await assert.rejects(call(), (e) => e instanceof ParallaxRateLimitError && e.status === 429 && e.retryAfter === 7);
  }
  assert.equal(server.seen.length, 2);
});

test("a server error is not retried and errors hold no key or private path", async (t) => {
  const server = await serving(t, (req) => req.path.includes("lookup_email")
    // crates/server/src/api/read.rs (lookup): a miss repeats the address.
    ? { status: 404, json: { error: "User not found", email: "sam@example.org" } }
    : { status: 502, text: `<html>${KEY}</html>` });
  const program = new ProgramClient({ baseUrl: server.baseUrl, key: KEY });
  const shown = (e) => inspect(e, { depth: 10 }) + JSON.stringify(e);
  await assert.rejects(program.lookupEmail("sam@example.org"), (e) =>
    e instanceof ParallaxApiError && e.status === 404 && !shown(e).includes("sam@") && !shown(e).includes(KEY));
  await assert.rejects(program.submissions.send(submission), (e) => e.status === 502 && !shown(e).includes(KEY));
  assert.equal(server.seen.length, 2);
});

test("a repeated credential is taken out of the error text", async (t) => {
  const server = await serving(t, () => ({ status: 401, json: { error: `bad token ${TOKEN}` } }));
  const app = new AppClient({ baseUrl: server.baseUrl, token: TOKEN });
  await assert.rejects(app.me(), (e) => e.error === "bad token [redacted]" && !e.message.includes(TOKEN));
});

test("redirects are not followed", async (t) => {
  const server = await serving(t, () => ({ status: 302, json: {}, headers: { location: "/elsewhere" } }));
  const app = new AppClient({ baseUrl: server.baseUrl, token: TOKEN });
  await assert.rejects(app.me(), ParallaxNetworkError);
  assert.equal(server.seen.length, 1);
});

test("timeout and abort signal", async (t) => {
  const server = await serving(t, () => "hang");
  const app = new AppClient({ baseUrl: server.baseUrl, token: TOKEN, timeoutMs: 50 });
  await assert.rejects(app.me(), ParallaxTimeoutError);
  const controller = new AbortController();
  const reason = new Error("stopped by me");
  const pending = app.me({ signal: controller.signal, timeoutMs: 5000 });
  setTimeout(() => controller.abort(reason), 20);
  await assert.rejects(pending, (e) => e === reason);
  await assert.rejects(app.me({ signal: AbortSignal.abort(reason) }), (e) => e === reason);
});

test("a failed connection does not pass on what fetch threw", async () => {
  const app = new AppClient({
    baseUrl: "https://parallax.example", token: TOKEN,
    fetch: () => Promise.reject(new TypeError(`bad header Bearer ${TOKEN}`)),
  });
  await assert.rejects(app.me(), (e) => e instanceof ParallaxNetworkError && !inspect(e).includes(TOKEN));
});

test("a success without JSON is an error", async (t) => {
  const server = await serving(t, () => ({ text: "<html>sign in</html>" }));
  await assert.rejects(new AppClient({ baseUrl: server.baseUrl, token: TOKEN }).me(), ParallaxNetworkError);
});

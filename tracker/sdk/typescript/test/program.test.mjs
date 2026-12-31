// Shapes from tests/submissions.rs (a_submission_goes_from_the_key_to_a_decision_an_appeal_and_its_answer) and the
// error codes of submissions/api.rs.
import assert from "node:assert/strict";
import test from "node:test";
import { ParallaxApiError, ParallaxError, ProgramClient } from "../dist/index.js";
import { serving } from "./fake.mjs";

const KEY = "kp_" + "k".repeat(43);
const out = (id, more = {}) => ({
  id, external_id: `sg-${id}`, participant: { id: 1, username: "ada" }, status: "waiting", round: 1,
  claimed_secs: 7200, counted_secs: 10800, approved_secs: null, decision: null, appeal: null, appeal_until_ms: null, ...more,
});
const sent = { external_id: "sg-1", participant: "ada", title: "Game", description: "A game.",
  repo_url: "https://github.com/example/game", demo_url: "https://example.org", projects: ["ada/site"],
  from: "2026-12-01", to: "2026-12-14", claimed_secs: 7200 };

const client = async (t, answer) => {
  const server = await serving(t, answer);
  return { server, program: new ProgramClient({ baseUrl: server.baseUrl, key: KEY }) };
};

test("send: 201 is new, 200 is a repeat, and the body is the server's", async (t) => {
  const { server, program } = await client(t, (_, n) => ({ status: n === 1 ? 201 : 200, json: out(9) }));
  const first = await program.submissions.send(sent);
  assert.deepEqual([first.repeat, first.submission.id, first.submission.claimed_secs], [false, 9, 7200]);
  assert.equal((await program.submissions.send(sent)).repeat, true);
  const [req] = server.seen;
  assert.deepEqual([req.method, req.path], ["POST", "/api/v1/program/submissions"]);
  assert.equal(req.headers["content-type"], "application/json");
  assert.equal(req.headers.authorization, `Bearer ${KEY}`);
  assert.deepEqual(JSON.parse(req.body), sent);
});

test("get, withdraw and appeal", async (t) => {
  const decision = { at_ms: 1, outcome: "approved", approved_secs: 3600,
    reasons: [{ code: "other_work", text: "Some time was on other work" }], message: "", cuts: [], checks: [] };
  const { server, program } = await client(t, () => ({ json: out(9, { status: "approved", decision }) }));
  assert.equal((await program.submissions.get(9)).decision.reasons[0].code, "other_work");
  await program.submissions.withdraw(9);
  await program.submissions.appeal(9, "The two hours were this project.");
  assert.deepEqual(server.seen.map((r) => [r.method, r.path, r.body]), [
    ["GET", "/api/v1/program/submissions/9", ""],
    ["POST", "/api/v1/program/submissions/9/withdraw", "{}"],
    ["POST", "/api/v1/program/submissions/9/appeal", '{"text":"The two hours were this project."}'],
  ]);
  await assert.rejects(program.submissions.get(1.5), ParallaxError);
});

test("list passes its filters, and all() pages by id", async (t) => {
  const page = (from, n) => Array.from({ length: n }, (_, i) => out(from + i));
  const { server, program } = await client(t, (req) => ({ json: {
    submissions: req.query.after_id ? page(501, 2) : page(1, 500),
  } }));
  const ids = [];
  for await (const s of program.submissions.all({ status: "waiting", since_ms: 5 })) ids.push(s.id);
  assert.equal(ids.length, 502);
  assert.deepEqual(server.seen.map((r) => r.query), [
    { status: "waiting", since_ms: "5" },
    { status: "waiting", since_ms: "5", after_id: "500" },
  ]);
  await program.submissions.list({ external_id: "g-1" });
  assert.deepEqual(server.seen[2].query, { external_id: "g-1" });
});

test("errors carry the server's code", async (t) => {
  const cases = [
    [401, "unauthorized"], [403, "not_connected"], [403, "banned"], [404, "not_found"], [400, "invalid"],
    [422, "no_time"], [409, "busy"], [409, "decided"],
  ];
  const { program } = await client(t, (_, n) => {
    const [status, code] = cases[n - 1];
    return { status, json: { error: "A sentence.", code, ...(code === "no_time" && { available_secs: 30 }) } };
  });
  for (const [status, code] of cases) {
    await assert.rejects(program.submissions.send(sent), (e) => e instanceof ParallaxApiError
      && e.status === status && e.code === code && e.error === "A sentence."
      && e.availableSecs === (code === "no_time" ? 30 : undefined));
  }
});

test("key, lookup and the reads about a person", async (t) => {
  const { server, program } = await client(t, (req) => (req.path.endsWith("/pictures/4/99")
    ? { text: "jpeg", headers: { "content-type": "image/jpeg" } } : { json: {} }));
  const days = { start: "2026-12-01", end: "2026-12-07" };
  await program.key();
  await program.people.lookup({ email: "ada@example.org" });
  await program.people.time(3, { ...days, projects: ["ada/site", "game"] });
  await program.people.timeline(3, days);
  await program.people.checks(3, days);
  await program.people.pictures(3, days);
  await program.people.windows(3, days);
  const picture = await program.people.picture(3, 4, 99);
  assert.deepEqual([picture.content_type, Buffer.from(picture.bytes).toString()], ["image/jpeg", "jpeg"]);
  const root = "/api/v1/program";
  assert.deepEqual(server.seen.map((r) => [r.method, r.path]), [
    ["GET", `${root}/key`], ["POST", `${root}/people/lookup`], ["GET", `${root}/people/3/time`],
    ["GET", `${root}/people/3/timeline`], ["GET", `${root}/people/3/checks`], ["GET", `${root}/people/3/pictures`],
    ["GET", `${root}/people/3/windows`],
    ["GET", `${root}/people/3/pictures/4/99`],
  ]);
  assert.equal(server.seen[1].body, '{"email":"ada@example.org"}');
  assert.deepEqual(server.seen[1].query, {});
  assert.deepEqual(server.seen[2].query, { ...days, projects: "ada/site,game" });
  assert.deepEqual(server.seen[3].query, days);
  assert.ok(server.seen.every((r) => r.headers.authorization === `Bearer ${KEY}`));
  await assert.rejects(program.people.time(0, days), ParallaxError);
});

test("claims: 201 is new, 200 is the one already held", async (t) => {
  const input = { user: "ada", projects: ["game"], start: "2026-12-01", end: "2026-12-07", external_ref: "ship-1", hours_claimed: 5 };
  const { server, program } = await client(t, (_, n) => ({ status: n === 1 ? 201 : 200, json: { id: 8 } }));
  assert.equal((await program.claims.create(input)).created, true);
  assert.equal((await program.claims.create(input)).created, false);
  assert.equal((await program.claims.get(8)).id, 8);
  assert.deepEqual(JSON.parse(server.seen[0].body), input);
  assert.deepEqual([server.seen[2].method, server.seen[2].path], ["GET", "/api/v1/program/claims/8"]);
});

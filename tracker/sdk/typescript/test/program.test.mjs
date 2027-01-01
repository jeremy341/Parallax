// Shapes and error codes from crates/server/src/submissions/data.rs.
import assert from "node:assert/strict";
import test from "node:test";
import { ParallaxApiError, ParallaxError, ProgramClient } from "../dist/index.js";
import { serving } from "./fake.mjs";

const KEY = "kp_" + "k".repeat(43);
const client = async (t, answer) => {
  const server = await serving(t, answer);
  return { server, program: new ProgramClient({ baseUrl: server.baseUrl, key: KEY }) };
};

test("errors carry the server's code", async (t) => {
  const cases = [[401, "unauthorized"], [403, "not_allowed"], [404, "not_found"], [400, "invalid"], [409, "conflict"]];
  const { program } = await client(t, (_, n) => {
    const [status, code] = cases[n - 1];
    return { status, json: { error: "A sentence.", code } };
  });
  for (const [status, code] of cases) {
    await assert.rejects(program.key(), (e) => e instanceof ParallaxApiError
      && e.status === status && e.code === code && e.error === "A sentence.");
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

test("time without projects sends no projects param", async (t) => {
  const { server, program } = await client(t, () => ({ json: {} }));
  await program.people.time(3, { start: "2026-12-01", end: "2026-12-07" });
  assert.deepEqual(server.seen[0].query, { start: "2026-12-01", end: "2026-12-07" });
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

// Answer shapes come from the server's tests, named at each one.
import assert from "node:assert/strict";
import test from "node:test";
import { AppClient, ParallaxError, PersonalClient, ProgramClient, PublicClient } from "../dist/index.js";
import { serving } from "./fake.mjs";

const PAT = "pat_" + "p".repeat(43);
const APP = "app_" + "a".repeat(43);
const KEY = "kp_" + "k".repeat(43);

// tests/read_api.rs, stats_have_hackatimes_shape
const stats = {
  data: {
    username: "Ada L", user_id: "7", status: "ok", start: "2026-06-01T00:00:00Z", end: "2026-06-03T00:00:00Z",
    total_seconds: 2700, daily_average: 1350, human_readable_total: "45m", streak: 2, unique_total_seconds: 220,
    languages: [{ name: "Rust", total_seconds: 240, text: "4m", hours: 0, minutes: 4, percent: 8.89,
      digital: "00:04:00", color: "#dea584" }],
  },
  trust_factor: { trust_level: "green", trust_value: 2 },
};

test("stats with a personal token: own routes, token in the header only", async (t) => {
  const server = await serving(t, (req) => ({ json: req.query.total_seconds ? { total_seconds: 1100 } : stats }));
  const { my } = new PersonalClient({ baseUrl: server.baseUrl, token: PAT });
  const got = await my.stats({ start_date: "2026-06-01", features: ["languages", "projects"],
    filter_by_project: ["acme/app"] });
  assert.equal(got.data.total_seconds, 2700);
  assert.equal(got.data.languages[0].color, "#dea584");
  assert.equal(await my.totalSeconds({ filter_by_category: ["ai coding"], no_ai_coding: false }), 1100);

  const [first, second] = server.seen;
  assert.equal(first.path, "/api/v1/users/my/stats");
  assert.deepEqual(first.query, { start_date: "2026-06-01", features: "languages,projects", filter_by_project: "acme/app" });
  assert.deepEqual(second.query, { total_seconds: "true", filter_by_category: "ai coding", no_ai_coding: "false" });
  for (const req of server.seen) {
    assert.equal(req.method, "GET");
    assert.equal(req.headers.authorization, `Bearer ${PAT}`);
    assert.ok(!req.url.includes("pat_"));
  }
});

test("a filter that would widen or split is refused before sending", async (t) => {
  const server = await serving(t, () => ({ json: stats }));
  const { my } = new PersonalClient({ baseUrl: server.baseUrl, token: PAT });
  for (const filter_by_project of [[], [""], ["a,b"]]) {
    assert.throws(() => my.stats({ filter_by_project }), ParallaxError);
  }
  for (const projects of [[], [""], ["  "]]) await assert.rejects(my.spans({ projects }), ParallaxError);
  assert.equal(server.seen.length, 0);
});

test("names are one path segment each, and dot segments are refused", async (t) => {
  const server = await serving(t, () => ({ json: { name: "acme/app" } }));
  const program = new ProgramClient({ baseUrl: server.baseUrl, key: KEY });
  await program.user("sample sam").project("acme/app?x#y");
  assert.equal(server.seen[0].url, "/api/v1/users/sample%20sam/project/acme%2Fapp%3Fx%23y");
  for (const bad of [".", "..", ""]) {
    assert.throws(() => program.user(bad), ParallaxError);
    assert.throws(() => program.user("ada").project(bad), ParallaxError);
  }
});

test("projects, spans and trust with a program key", async (t) => {
  const server = await serving(t, (req) => ({ json:
    req.path.endsWith("/spans") ? { spans: [{ start_time: 1780272000.5, end_time: 1780272100, duration: 100 }] }
      : req.path.endsWith("/trust_factor") ? { trust_level: "blue", trust_value: 0 }
        : req.path.includes("/lookup_") ? { user_id: 42, slack_uid: "U0" }
          : { projects: ["a", "b"] } }));
  const program = new ProgramClient({ baseUrl: server.baseUrl, key: KEY });
  const ada = program.user(42);
  assert.deepEqual(await ada.projectNames({ start: "2026-06-01" }), ["a", "b"]);
  await ada.projectDetails({ projects: ["a", "b"] });
  assert.equal((await ada.spans({ projects: ["has, comma"] }))[0].duration, 100);
  await ada.spans({ projects: ["a", "b"] });
  assert.equal((await ada.trustFactor()).trust_level, "blue");
  assert.equal((await program.lookupSlackId("U0")).user_id, 42);
  assert.deepEqual(server.seen.map((r) => [r.path, r.query]), [
    ["/api/v1/users/42/projects", { start: "2026-06-01" }],
    ["/api/v1/users/42/projects/details", { projects: "a,b" }],
    ["/api/v1/users/42/heartbeats/spans", { project: "has, comma" }],
    ["/api/v1/users/42/heartbeats/spans", { filter_by_project: "a,b" }],
    ["/api/v1/users/42/trust_factor", {}],
    ["/api/v1/users/lookup_slack_uid/U0", {}],
  ]);
});

test("a participant's token reads the authenticated routes", async (t) => {
  // tests/connections.rs: hours, projects, streak and me as a connected app gets them.
  const server = await serving(t, (req) => ({ json: {
    "/api/v1/authenticated/hours": { start_date: "2026-05-01", end_date: "2026-06-02", total_seconds: 12100 },
    "/api/v1/authenticated/projects": { projects: [{ name: "ada/diary", total_seconds: 7200, archived: false,
      most_recent_heartbeat: "2026-06-01T10:00:00Z", languages: [] }] },
    "/api/v1/authenticated/streak": { streak_days: 3 },
    "/api/v1/authenticated/me": { id: 1, username: "ada", emails: [], trust_factor: { trust_level: "blue", trust_value: 0 } },
  }[req.path] }));
  const app = new AppClient({ baseUrl: server.baseUrl, token: APP });
  assert.equal((await app.hours({ start_date: "2026-05-01", end_date: "2026-06-02" })).total_seconds, 12100);
  assert.equal((await app.projects({ include_archived: true }))[0].name, "ada/diary");
  assert.equal(await app.streak(), 3);
  assert.equal((await app.me()).username, "ada");
  assert.deepEqual(server.seen[1].query, { include_archived: "true" });
  assert.ok(server.seen.every((r) => r.headers.authorization === `Bearer ${APP}`));
});

// tests/hackatime_reads.rs, project_time_has_hackatimes_shape_and_errors; tests/connections.rs, token/info.
test("project time and token info with a participant's token", async (t) => {
  const server = await serving(t, (req) => ({ json: req.path === "/oauth/token/info"
    ? { resource_owner_id: 1, scope: ["read"], expires_in: 504911000, application: { uid: "games" }, created_at: 1798000000 }
    : { user_id: 1, banned: false, total_seconds: 900, ai_seconds: 600, lapse_seconds: 0, projects: [] } }));
  const app = new AppClient({ baseUrl: server.baseUrl, token: APP });
  const days = { start_date: "2026-06-01", end_date: "2026-06-02" };
  assert.equal((await app.projectTime({ projects: ["open", "other"], ...days })).total_seconds, 900);
  assert.deepEqual((await app.tokenInfo()).scope, ["read"]);
  await assert.rejects(app.projectTime({ projects: [], ...days }), ParallaxError);
  assert.deepEqual(server.seen.map((r) => [r.path, r.query]), [
    ["/api/v1/authenticated/project_time", { projects: "open,other", ...days }],
    ["/oauth/token/info", {}],
  ]);
  assert.ok(server.seen.every((r) => r.headers.authorization === `Bearer ${APP}`));
});

test("insufficient scope is typed by status and the server's word", async (t) => {
  // tests/connections.rs: 403 {"error":"insufficient_scope"}
  const server = await serving(t, () => ({ status: 403, json: { error: "insufficient_scope" } }));
  await assert.rejects(new AppClient({ baseUrl: server.baseUrl, token: APP }).me(),
    { name: "ParallaxApiError", status: 403, error: "insufficient_scope" });
});

// crates/server/src/submissions/api.rs (program).
test("an unverified program is told so by the code", async (t) => {
  const server = await serving(t, () => ({ status: 403, json: { error: "Only verified programs", code: "not_verified" } }));
  await assert.rejects(new ProgramClient({ baseUrl: server.baseUrl, key: KEY }).people.lookup({ id: 1 }),
    { name: "ParallaxApiError", status: 403, code: "not_verified" });
});

test("the leaderboard and public reads send no credential", async (t) => {
  const server = await serving(t, () => ({ json: { period: "daily", entries: [] } }));
  const pub = new PublicClient({ baseUrl: server.baseUrl });
  await pub.leaderboard.daily({ limit: 10 });
  await pub.leaderboard.weekly();
  assert.deepEqual(server.seen.map((r) => [r.path, r.query, r.headers.authorization]), [
    ["/api/v1/leaderboard/daily", { limit: "10" }, undefined],
    ["/api/v1/leaderboard/weekly", {}, undefined],
  ]);
});

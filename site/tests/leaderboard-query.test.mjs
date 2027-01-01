import assert from "node:assert/strict";
import { test } from "node:test";
import { leaderboardFrom, leaderboardQuery } from "../src/app/leaderboard-query.ts";

test("a language is only asked for a week or a month", () => {
  assert.deepEqual(leaderboardFrom(new URLSearchParams("language=Rust")), { period: "today", language: "", find: "" });
  assert.equal(leaderboardQuery({ period: "today", language: "Rust", find: "" }), "period=today");
  assert.equal(leaderboardQuery({ period: "month", language: "C#", find: " a" }), "period=month&language=C%23&find=+a");
});

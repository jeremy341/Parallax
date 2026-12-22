import assert from "node:assert/strict";
import test from "node:test";
import { sampleLeaderboard } from "../src/app/sample.ts";

test("demo leaderboard rows identify the people as samples and keep period totals consistent", () => {
  const today = sampleLeaderboard("today");
  const week = sampleLeaderboard("week");

  assert.ok(today.length > 0);
  assert.ok(today.every((row) => row.name.startsWith("Sample ") && row.username.startsWith("sample-")));
  assert.deepEqual(week.map(({ rank, username, streak_days }) => ({ rank, username, streak_days })),
    today.map(({ rank, username, streak_days }) => ({ rank, username, streak_days })));
  assert.ok(week.every((row, index) => row.counted_s > today[index].counted_s));
});

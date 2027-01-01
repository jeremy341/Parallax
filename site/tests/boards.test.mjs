import assert from "node:assert/strict";
import { test } from "node:test";
import { periodFrom, ranked } from "../src/app/boards.ts";

const member = (username, today_s, week_s) => ({ username, today_s, week_s, month_s: week_s });

test("members are ordered by the chosen period, and equal times share a rank", () => {
  const members = [member("cy", 0, 100), member("ada", 50, 300), member("bob", 90, 100)];
  assert.deepEqual(ranked(members, "week").map((r) => [r.member.username, r.rank]), [["ada", 1], ["bob", 2], ["cy", 2]]);
  assert.deepEqual(ranked(members, "today").map((r) => r.member.username), ["bob", "ada", "cy"]);
});

test("an unknown period is the last 7 days", () => {
  assert.equal(periodFrom(null), "week");
  assert.equal(periodFrom("year"), "week");
  assert.equal(periodFrom("month"), "month");
});

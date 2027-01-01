import assert from "node:assert/strict";
import { test } from "node:test";
import { goalName, historySummary, periodLabel } from "../src/app/goal-rules.ts";

test("a goal is named by its period, project and languages", () => {
  assert.equal(goalName({ period: "month", project: "ada/game", languages: ["Go", "Rust"] }), "This month · ada/game · Go, Rust");
  assert.equal(goalName({ period: "day", project: null, languages: [] }), "Today · all projects");
});

test("past periods are summed up in words", () => {
  const of = (...results) => historySummary(results.map((result) => ({ result })));
  assert.equal(of("hit", "miss", "off", "hit"), "2 reached, 1 missed, 1 day off");
  assert.equal(of("miss"), "0 reached, 1 missed");
});

test("a past period is named by what it was", () => {
  assert.equal(periodLabel("day", "2026-12-31"), "Dec 31");
  assert.equal(periodLabel("week", "2026-12-21"), "Week from Dec 21");
  assert.equal(periodLabel("month", "2026-12-01"), "December 2026");
});

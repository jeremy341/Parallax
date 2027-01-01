import assert from "node:assert/strict";
import { test } from "node:test";
import { changes, historyStart, minuteChange, periodsOf } from "../src/app/compare.ts";

const entry = (date, project, counted_s, agent_s = 0) => ({ date, hour: 9, project, language: "", editor: "", os: "linux", kind: "editing", counted_s, agent_s });
const days = (first, count) => Array.from({ length: count }, (_, i) => new Date(Date.UTC(2026, 11, first + i)).toISOString().slice(0, 10));

test("history starts on the first day with anything recorded", () => {
  assert.equal(historyStart([entry("2026-12-09", "a", 0), entry("2026-12-11", "a", 60), entry("2026-12-10", "a", 0, 60)]), "2026-12-10");
  assert.equal(historyStart([]), undefined);
});

test("the earlier period must be covered, or only the last week is compared, or nothing", () => {
  const range = days(11, 10);
  assert.deepEqual(periodsOf(range, "2026-12-01"), { current: range, previous: days(1, 10), lastWeek: false });
  assert.deepEqual(periodsOf(range, "2026-12-02"), { current: days(14, 7), previous: days(7, 7), lastWeek: true });
  assert.equal(periodsOf(range, "2026-12-08"), undefined);
  assert.equal(periodsOf(days(11, 7), "2026-12-05"), undefined);
  assert.equal(periodsOf(range, undefined), undefined);
});

test("changes add up each period, whole totals included past the shown rows", () => {
  const periods = { current: days(3, 2), previous: days(1, 2), lastWeek: false };
  const found = changes([entry("2026-12-01", "a", 600), entry("2026-12-03", "a", 900), entry("2026-12-04", "b", 120), entry("2026-11-30", "b", 999)], periods, 1);
  assert.deepEqual(found, { rows: [{ name: "a", now: 900, before: 600 }], now: 1020, before: 600, more: 1 });
});

test("the change is taken between the minutes shown", () => {
  assert.equal(minuteChange(119, 60), 0);
  assert.equal(minuteChange(60, 180), -120);
});

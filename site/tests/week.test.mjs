import assert from "node:assert/strict";
import test from "node:test";
import { weekNotes } from "../src/app/week.ts";

const sum = (counted_s) => ({ counted_s, days_worked: 0, best: null, top: null });
const week = { from: "2026-06-08", to: "2026-06-14", running: true, compared_days: 3, first_day: "2026-05-01", total: sum(7200), previous: sum(3600) };

test("a running week says which days it is set beside, and that today is not over", () => {
  assert.deepEqual(weekNotes(week), ["Monday to Wednesday of this week against Monday to Wednesday of the week before. Wednesday isn’t over yet.", "1h 0m more counted."]);
  assert.match(weekNotes({ ...week, compared_days: 1 })[0], /^Monday of this week against Monday of the week before/);
});

test("a finished week is set beside the whole of the one before", () => {
  const done = { ...week, running: false, compared_days: 7, total: sum(3600), previous: sum(3640) };
  assert.deepEqual(weekNotes(done), ["The whole week against the whole of the one before.", "The counted time is the same."]);
});

test("a history that starts late is said, not compared as if it were whole", () => {
  assert.match(weekNotes({ ...week, first_day: "2026-06-03" })[1], /partway through the week before/);
  const none = (first_day) => weekNotes({ ...week, previous: null, first_day })[0];
  assert.match(none("2026-06-09"), /first week with counted time/);
  assert.match(none("2026-06-05"), /after the days this would be compared with/);
  assert.match(none(null), /Nothing had been counted/);
  assert.match(none("2026-07-01"), /Nothing had been counted/);
});

import assert from "node:assert/strict";
import test from "node:test";
import "./resolve-ts.mjs";

const { axisScale, bucketsOf, changes, historyStart, kindStacks, minuteChange, periodsOf, projectSeries, runningSum } = await import("../src/lib/data/trends.ts");
const { bandTotals, dayHours, dayLengths, hourTotals, longestRun, qualifies, weekdayAverages } = await import("../src/lib/data/habits.ts");
const { datesIn } = await import("../src/lib/data/analytics.ts");

const entry = (date, hour, counted_s, rest = {}) => ({ date, hour, project: "game", language: "", editor: "", os: "windows", kind: "editing", counted_s, agent_s: 0, ...rest });
/** 2026-12-01 was a Tuesday. */
const dec = (from, to) => Array.from({ length: to - from + 1 }, (_, i) => `2026-12-${String(from + i).padStart(2, "0")}`);

test("the history starts at the first day with any time, not at the first day read", () => {
  assert.equal(historyStart([entry("2026-12-03", 9, 0), entry("2026-12-05", 9, 60), entry("2026-12-04", 9, 60)]), "2026-12-04");
  assert.equal(historyStart([entry("2026-12-05", 9, 60)], { "2026-12-02": 30, "2026-12-01": 0 }), "2026-12-02");
  assert.equal(historyStart([]), undefined);
  assert.equal(historyStart(undefined), undefined);
});

test("a range is compared with the one before only where the history covers it", () => {
  const whole = periodsOf(dec(11, 20), "2026-12-01");
  assert.equal(whole.lastWeek, false);
  assert.deepEqual([whole.previous[0], whole.previous.at(-1)], ["2026-12-01", "2026-12-10"]);
  const week = periodsOf(dec(1, 30), "2026-12-01");
  assert.equal(week.lastWeek, true);
  assert.deepEqual([week.current[0], week.previous[0], week.previous.at(-1)], ["2026-12-24", "2026-12-17", "2026-12-23"]);
  assert.equal(periodsOf(dec(1, 5), "2026-12-01"), undefined);
  assert.equal(periodsOf(dec(1, 10), "2026-12-01"), undefined);
  assert.equal(periodsOf(dec(5, 5), undefined), undefined);
});

test("weeks start on Monday and count only the chosen days", () => {
  const { buckets, at } = bucketsOf(dec(1, 14), true);
  assert.deepEqual(buckets, [{ date: "2026-12-01", days: 6 }, { date: "2026-12-07", days: 7 }, { date: "2026-12-14", days: 1 }]);
  assert.equal(at.get("2026-12-06"), 0);
  assert.equal(at.get("2026-12-07"), 1);
  assert.deepEqual(runningSum([1, 0, 4]), [1, 1, 5]);
});

test("kinds are stacked in the order of the split and leave out what never happened", () => {
  const { series, values } = kindStacks([entry("2026-12-02", 9, 100, { kind: "bridge" }), entry("2026-12-01", 9, 50), entry("2026-12-01", 10, 25, { kind: "reading" }), entry("2026-11-01", 9, 999)], dec(1, 3), false);
  assert.deepEqual(series.map((s) => [s.key, s.value]), [["edit", 50], ["talk", 25], ["gap", 100]]);
  assert.deepEqual(values, [[50, 25, 0], [0, 0, 100], [0, 0, 0]]);
});

test("projects keep their own time per day, biggest first, and say how many are left out", () => {
  const rows = [entry("2026-12-01", 9, 10, { project: "a" }), entry("2026-12-02", 9, 40, { project: "b" }), entry("2026-12-02", 10, 5, { project: "a" }), entry("2026-12-02", 10, 1, { project: "c" })];
  const out = projectSeries(rows, dec(1, 2), false, 2);
  assert.deepEqual(out.rows, [{ name: "b", total: 40, values: [0, 40] }, { name: "a", total: 15, values: [10, 5] }]);
  assert.equal(out.more, 1);
});

test("a project's change is read from the two periods alone", () => {
  const periods = { current: dec(8, 9), previous: dec(6, 7), lastWeek: false };
  const out = changes([entry("2026-12-06", 9, 600, { project: "old" }), entry("2026-12-08", 9, 120, { project: "new" }), entry("2026-12-01", 9, 9999, { project: "new" })], periods, 5);
  assert.deepEqual(out, { rows: [{ name: "old", now: 0, before: 600 }, { name: "new", now: 120, before: 0 }], more: 0 });
  // As shown: 1m and 2m differ by a minute, whatever the seconds.
  assert.equal(minuteChange(120, 119), 60);
});

test("an axis never has more than a handful of steps", () => {
  assert.deepEqual(axisScale(20 * 60).ticks.map((s) => s / 60), [0, 5, 10, 15, 20]);
  assert.deepEqual(axisScale(106 * 3600).ticks.map((s) => s / 3600), [0, 25, 50, 75, 100, 125]);
  for (const hours of [25, 51, 99, 260, 1225, 8760]) {
    const { top, ticks } = axisScale(hours * 3600);
    assert.ok(top >= hours * 3600 && ticks.length >= 3 && ticks.length <= 6, String(hours));
  }
});

test("hours by date and part of the day add up to the counted time", () => {
  const grid = dayHours([entry("2026-12-01", 0, 60), entry("2026-12-01", 23, 30), entry("2026-12-02", 12, 90), entry("2026-11-30", 12, 500)], dec(1, 2));
  const hours = hourTotals(grid);
  assert.deepEqual([hours[0], hours[12], hours[23]], [60, 90, 30]);
  assert.deepEqual(bandTotals(hours).map((b) => [b.id, b.seconds]), [["night", 60], ["morning", 0], ["afternoon", 90], ["evening", 30]]);
});

test("a weekday's average counts the days with nothing", () => {
  const days = weekdayAverages(dec(1, 14), new Map([["2026-12-01", 3600]]));
  assert.deepEqual(days[1], { total: 3600, days: 2, average: 1800 });
  assert.deepEqual(days[0], { total: 0, days: 2, average: 0 });
});

test("streaks and day lengths use the same threshold", () => {
  const seconds = new Map([["2026-12-01", 900], ["2026-12-02", 899], ["2026-12-03", 901], ["2026-12-04", 7200]]);
  assert.equal(longestRun(dec(1, 5), seconds, 900), 2);
  assert.equal(longestRun(dec(1, 5), seconds, 0), 4);
  assert.equal(qualifies(0, 0), false);
  assert.deepEqual(dayLengths(dec(1, 5), seconds).map((b) => b.days), [1, 1, 2, 0, 0, 1, 0]);
  assert.equal(datesIn("7", "2026-12-07").length, 7);
});

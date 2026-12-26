import assert from "node:assert/strict";
import test from "node:test";
import "./resolve-ts.mjs";

const { accountsFor, hourly, projectSplits, splitOf, splitSum } = await import("../src/lib/data/split.ts");

const span = (from, to, kind) => ({ start_h: from / 60, end_h: to / 60, class: kind });
const near = (got, want) => assert.ok(Math.abs(got - want) < 0.001, `${got} is not ${want}`);

test("the split regroups counted time and adds up to it, unknown kinds included", () => {
  const split = splitOf([
    { kind: "editing", seconds: 100 }, { kind: "typing", seconds: 10 }, { kind: "reading", seconds: 20 },
    { kind: "terminal", seconds: 5 }, { kind: "testing", seconds: 6 }, { kind: "bridge", seconds: 7 },
    { kind: "trip", seconds: 1 }, { kind: "interaction", seconds: 3 }, { kind: "from-a-newer-server", seconds: 4 },
  ]);
  assert.deepEqual(split, { edit: 100, talk: 30, term: 11, gap: 8, other: 7 });
  assert.equal(splitSum(split), 156);
});

test("a split is only used for a total it accounts for", () => {
  const split = splitOf([{ kind: "editing", seconds: 3000 }]);
  assert.ok(accountsFor(split, 3030));
  assert.ok(!accountsFor(split, 3600));
});

test("project splits come from the chosen days only", () => {
  const entry = (date, project, kind, counted_s) => ({ date, project, kind, counted_s, agent_s: 999 });
  const splits = projectSplits([entry("2026-01-02", "a", "editing", 60), entry("2026-01-02", "a", "reading", 30), entry("2026-01-01", "a", "editing", 500)], new Set(["2026-01-02"]));
  assert.deepEqual(splits.get("a"), { edit: 60, talk: 30, term: 0, gap: 0, other: 0 });
});

test("an interval crossing hours is split at them, and the columns add up to the counted time", () => {
  const day = hourly([span(9 * 60 + 40, 11 * 60 + 15, "editing"), span(14 * 60, 14 * 60 + 30, "reading")], 24);
  assert.equal(day.lo, 9);
  assert.deepEqual(day.seconds, [20 * 60, 60 * 60, 15 * 60, 0, 0, 30 * 60]);
  assert.equal(day.seconds.reduce((a, b) => a + b), 125 * 60);
});

test("overlapping devices count once", () => {
  const day = hourly([span(480, 540, "editing"), span(510, 550, "reading")], 24);
  assert.equal(day.seconds.reduce((a, b) => a + b), 70 * 60);
});

test("there are at least six columns, padded back from the last counted hour", () => {
  assert.equal(hourly([span(22 * 60, 22 * 60 + 5, "editing")], 24).lo, 17);
  assert.deepEqual(hourly([span(30, 40, "editing")], 24), { lo: 0, seconds: [600, 0, 0, 0, 0, 0] });
  assert.deepEqual(hourly([], 24), { lo: 0, seconds: [] });
});

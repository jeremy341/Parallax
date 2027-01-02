import assert from "node:assert/strict";
import test from "node:test";
import "./resolve-ts.mjs";

const { accountsFor, projectSplits, splitOf, splitSum } = await import("../src/lib/data/split.ts");


test("the split regroups counted time and adds up to it, unknown kinds included", () => {
  const split = splitOf([
    { kind: "editing", seconds: 100 }, { kind: "typing", seconds: 10 }, { kind: "reading", seconds: 20 },
    { kind: "terminal", seconds: 5 }, { kind: "testing", seconds: 6 }, { kind: "bridge", seconds: 7 },
    { kind: "trip", seconds: 1 }, { kind: "interaction", seconds: 3 }, { kind: "from-a-newer-server", seconds: 4 },
  ]);
  assert.deepEqual(split, { edit: 100, write: 13, read: 20, term: 11, gap: 8, other: 4 });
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
  assert.deepEqual(splits.get("a"), { edit: 60, write: 0, read: 30, term: 0, gap: 0, other: 0 });
});

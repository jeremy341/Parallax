import assert from "node:assert/strict";
import test from "node:test";
import "./resolve-ts.mjs";

const { accountsFor, agentAlone, countedStretches, dayBlocks, projectSplits, splitOf, splitSum, stripDomain, stripTicks } = await import("../src/lib/data/split.ts");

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

test("a short piece joins its neighbour and the block keeps the mix", () => {
  const blocks = dayBlocks([span(480, 540, "editing"), span(540, 541, "reading"), span(541, 570, "editing"), span(600, 620, "terminal")], 24);
  assert.equal(blocks.length, 2);
  near(blocks[0].seconds, 90 * 60);
  near(blocks[0].split.talk, 60);
  near(blocks[1].split.term, 20 * 60);
});

test("overlapping devices are not counted twice", () => {
  const [block] = countedStretches([span(480, 540, "editing"), span(510, 550, "reading")], 24);
  near(block.seconds, 70 * 60);
  near(splitSum(block.split), 70 * 60);
});

test("a break of more than five minutes starts a new stretch", () => {
  const stretches = countedStretches([span(480, 500, "editing"), span(504, 520, "editing"), span(530, 540, "editing")], 24);
  assert.equal(stretches.length, 2);
  near(stretches[0].seconds, 36 * 60);
});

test("agent-alone time is what no counted span covers", () => {
  const alone = agentAlone([{ start_h: 8, end_h: 10 }], [span(510, 540, "editing")], 24);
  assert.deepEqual(alone, [{ start_h: 8, end_h: 8.5 }, { start_h: 9, end_h: 10 }]);
});

test("the strip opens on whole hours around the day, at least four wide", () => {
  assert.deepEqual(stripDomain([{ start_h: 9.2, end_h: 9.8 }], 24), [8, 12]);
  assert.deepEqual(stripDomain([{ start_h: 22.5, end_h: 23.5 }], 24), [20, 24]);
  assert.deepEqual(stripTicks(8, 17), [8, 10, 12, 14, 17]);
});

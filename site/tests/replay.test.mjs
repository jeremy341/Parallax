import assert from "node:assert/strict";
import test from "node:test";
import { atMoment, clock } from "../src/app/replay.ts";

const spans = [
  { start_s: 3600, end_s: 7200, project: "a", kind: "editing" },
  { start_s: 9000, end_s: 9600, project: "b", kind: "testing" },
];

test("a replay counts only what had happened by the chosen moment", () => {
  assert.equal(atMoment(spans, 3000).total, 0);
  const half = atMoment(spans, 5400);
  assert.deepEqual([half.total, half.projects.get("a"), half.now?.project], [1800, 1800, "a"]);
  assert.equal(atMoment(spans, 8000).now, undefined);
  const all = atMoment(spans, 86_400);
  assert.deepEqual([all.total, all.projects.get("b"), all.kinds.get("editing")], [4200, 600, 3600]);
  assert.equal(clock(9060), "02:31");
});

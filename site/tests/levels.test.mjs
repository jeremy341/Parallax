import assert from "node:assert/strict";
import { test } from "node:test";
import { levelProgress, milestoneName, milestoneSoFar } from "../src/app/levels.ts";

test("progress runs from one level to the next", () => {
  assert.equal(levelProgress({ counted_s: 45000, level_from_s: 32400, next_level_s: 57600 }), 0.5);
  assert.equal(levelProgress({ counted_s: 0, level_from_s: 0, next_level_s: 3600 }), 0);
});

test("an unreached milestone never reads as reached", () => {
  assert.equal(milestoneSoFar({ kind: "hours", target: 10, value: 9.9 }), "9 of 10");
  assert.equal(milestoneSoFar({ kind: "hours", target: 10, value: 10 }), "9 of 10");
  assert.equal(milestoneSoFar({ kind: "commit", target: 1, value: 0 }), "Not yet");
  assert.equal(milestoneName({ kind: "hours", target: 1000 }), "1,000 counted hours");
});

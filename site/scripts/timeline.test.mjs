import assert from "node:assert/strict";
import { test } from "node:test";
import { clock, splitSeconds, timelineSegments } from "../src/app/day.ts";

const period = (start_h, end_h) => ({ start_h, end_h });
const counted = (start_h, end_h) => ({ ...period(start_h, end_h), class: "editing" });
const shape = ({ start_h, end_h, state }) => [start_h, end_h, state];

test("keeps clock intervals aligned and counts overlap once", () => {
  const result = timelineSegments(
    [counted(8, 9.5), counted(8.5, 9)],
    [period(9, 10), period(9.25, 9.75)],
    [period(10.25, 10.75)],
  );
  assert.deepEqual(result.slices.map(shape), [
    [8, 9, "solo"],
    [9, 9.5, "together"],
    [9.5, 10, "agentOnly"],
    [10, 10.25, "unknown"],
    [10.25, 10.75, "idle"],
    [10.75, 11, "unknown"],
  ]);
  const totals = splitSeconds(result.slices);
  assert.deepEqual(totals, { solo: 3600, together: 1800, agentOnly: 1800 });
  assert.equal(totals.solo + totals.together, 5400);
});

test("keeps missing agent periods distinct from reported zero and preserves reported boundaries", () => {
  const spans = [counted(8.005, 8.01)];
  assert.deepEqual(timelineSegments(spans).slices.map(shape), [
    [8, 8.005, "unknown"], [8.005, 8.01, "counted"], [8.01, 9, "unknown"],
  ]);
  assert.equal(timelineSegments(spans, []).slices[1].state, "solo");
  assert.equal(clock(8.005, true), "08:00:18");
  assert.deepEqual(timelineSegments([], []).slices, []);
  assert.ok(timelineSegments([counted(24.25, 24.5)]).slices.some((slice) => slice.end_h === 24.5));
});

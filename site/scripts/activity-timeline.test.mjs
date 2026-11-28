import assert from "node:assert/strict";
import test from "node:test";
import { activityClock, activityWindows, mergePeriods, secondsIn } from "../src/app/activity.ts";

const span = (start_h, end_h, kind) => ({ start_h, end_h, ...(kind ? { class: kind } : {}) });

test("lane duration and overlap use union rather than summed parallel work", () => {
  const { lanes, overlap } = activityWindows(
    [span(1, 2, "typing"), span(1.5, 2.5, "editing"), span(3, 4, "testing"), span(4, 4.5, "bridge")],
    24,
    [span(1.75, 3)],
    [span(1.25, 2), span(1.75, 3.25)],
  );
  assert.deepEqual(overlap, [span(1.25, 2.5), span(3, 3.25)]);
  assert.equal(secondsIn(overlap), 5400);
  assert.equal(secondsIn(lanes.agent), 7200);
  assert.equal(secondsIn(lanes.agent, 2, 2.25), 900);
  assert.deepEqual(lanes.other, [span(4, 4.5)]);
});

test("an unknown agent timeline is not treated as reported zero", () => {
  assert.equal(activityWindows([], 24).overlap, undefined);
  assert.deepEqual(activityWindows([], 24, undefined, []).overlap, []);
});

test("timeline cuts pieces to the real day and ignores invalid spans", () => {
  assert.deepEqual(mergePeriods([span(24, 26), span(23, 24), span(40, 39), span(-1, 2), span(6, Number.NaN)], 0, 25),
    [span(0, 2), span(23, 25)]);
});

test("repeated wall times keep distinct offsets and spring clock skips nonexistent times", () => {
  const berlin = (start, end) => activityClock({ timezone: "Europe/Berlin", day_start_ts: Date.parse(start) / 1000, day_end_ts: Date.parse(end) / 1000 });
  const autumn = berlin("2026-10-24T22:00Z", "2026-10-25T23:00Z");
  assert.equal(autumn.hours, 25);
  assert.equal(autumn.label(2), "02:00");
  assert.equal(autumn.label(3), "02:00");
  assert.notEqual(autumn.label(2, true), autumn.label(3, true));
  assert.equal(autumn.label(25), "24:00");
  const spring = berlin("2026-03-28T23:00Z", "2026-03-29T22:00Z");
  assert.equal(spring.hours, 23);
  assert.equal(spring.label(2), "03:00");
});

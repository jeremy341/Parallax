import assert from "node:assert/strict";
import test from "node:test";
import { activityClock, activityDomain, activityTicks, activityWindows, countedBreakdown, COUNTED_LANES, mergePeriods, secondsIn, SIGNAL_LANES, timelineBlocks, timelineRows } from "../src/app/activity.ts";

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
  assert.deepEqual(lanes.bridge, [span(4, 4.5)]);
  assert.deepEqual(lanes.other, []);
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

test("the default domain pads observed activity, supports short or edge cases, and can be expanded", () => {
  assert.deepEqual(activityDomain([span(8, 17.95)], 24), [7.5, 18.5]);
  assert.deepEqual(activityDomain([span(8, 17.95)], 24, true), [0, 24]);
  assert.deepEqual(activityDomain([span(0.1, 0.2)], 23), [0, 2]);
  assert.deepEqual(activityDomain([span(24.8, 24.9)], 25), [23, 25]);
  assert.deepEqual(activityDomain([], 25), [0, 25]);
  assert.deepEqual(activityDomain([span(NaN, 8), span(31, 33)], 25), [0, 25]);
  assert.deepEqual(activityTicks(7.5, 18.5), [7.5, 10, 12, 14, 16, 18.5]);
});

// The categories are shades of one accent, so contrast between marks is not promised.
// Each still needs its own mark, and the legend names every one with its time.
test("the palette gives every category a different mark", () => {
  const palette = [...COUNTED_LANES, ...SIGNAL_LANES].map((lane) => lane.colour);
  assert.equal(new Set(palette).size, palette.length);
});

test("segment timestamps retain seconds independently from compact axis ticks", () => {
  assert.equal(activityClock().label(9 + 17 / 3600, true), "09:00:17");
  assert.equal(activityClock().label(9 + 17 / 3600), "09:00");
});

test("credited shares use only timed credited categories, without an unobserved remainder", () => {
  const d = countedBreakdown([span(9, 9.5, "editing"), span(9.25, 9.5, "editing"), span(12, 13, "testing")], 24);
  assert.deepEqual(d.rows.map(({ id, seconds }) => ({ id, seconds })), [{ id: "editing", seconds: 1800 }, { id: "testing", seconds: 3600 }]);
  assert.equal(d.seconds, 5400);
  assert.equal(d.overlaps, false);
  assert.deepEqual(countedBreakdown([], 24), { rows: [], seconds: 0, overlaps: false });
});

test("legacy spans that double-classify the same minute flag the category split as unreliable", () => {
  assert.equal(countedBreakdown([span(9, 9.5, "editing"), span(9.25, 10, "typing")], 24).overlaps, true);
  assert.equal(countedBreakdown([span(9, 9.5, "editing"), span(9.5, 10, "typing")], 24).overlaps, false);
});

test("compact lanes classify human activity by evidence, not by concurrent runtime", () => {
  const { lanes } = activityWindows(
    [span(9, 10, "editing"), span(10, 10.1, "reading"), span(10.2, 10.3, "interaction"), span(10.5, 11, "docs")],
    24, [span(6, 6.01), span(9, 11)], [span(9.5, 10.4)], true,
  );
  const summary = timelineRows(lanes);
  assert.deepEqual(summary.map(({ row, kind }) => [row, kind.id, kind.counted]), [
    ["human", "editing", true], ["agent", "agent", false], ["assisted", "reading", true],
    ["assisted", "interaction", true], ["human", "docs", true],
  ]);
  assert.equal(summary[0].period.end_h, 10);
  assert.equal(timelineRows(lanes, true).filter((entry) => entry.row === "input" || entry.row === "outside").every(({ kind }) => !kind.counted), true);
  assert.equal(timelineRows(lanes, true)[0].period.start_h, 6);
  assert.ok(activityDomain(summary.map(({ period }) => period), 24)[0] > 6);
});

test("nearby bars share one outline but gaps and overlapping records never add time", () => {
  const { lanes } = activityWindows([
    span(9, 9.1, "editing"), span(9.05, 9.15, "testing"), span(9.2, 9.3, "editing"),
    span(9.4, 9.5, "editing"), span(9.12, 9.2, "interaction"),
  ], 24);
  const rows = timelineRows(lanes);
  const blocks = timelineBlocks(rows, 9, 10, 100);
  assert.deepEqual(blocks.map(b => [b.row, b.members.length, b.seconds]), [
    ["human", 3, 900], ["assisted", 1, 288], ["human", 1, 360],
  ]);
  assert.deepEqual(blocks[0].period, span(9, 9.3));
  assert.deepEqual(blocks[0].reported, [span(9, 9.15), span(9.2, 9.3)]);
  const exact = timelineBlocks(rows, 9, 10, 100, true);
  assert.equal(exact.length, 5);
  assert.ok(exact.every(block => block.members.length === 1));
  assert.equal(timelineBlocks(rows, 9, 10, 1000).filter(b => b.row === "human").length, 3);
});

test("zoom does not join long breaks on narrow screens, and clips reported time", () => {
  const { lanes } = activityWindows([span(8, 9, "editing"), span(9.1, 10, "editing")], 24);
  const rows = timelineRows(lanes);
  assert.equal(timelineBlocks(rows, 0, 24, 80).length, 2);
  assert.equal(timelineBlocks(rows, 8.5, 9.5, 80)[0].seconds, 1800);
  assert.equal(timelineBlocks(rows, 8.5, 9.5, 80, true)[0].seconds, 3600);
});

test("future counted kinds are shown in the unclassified lane", () => {
  const future = [span(9, 10, "future_kind")];
  const { lanes } = activityWindows(future, 24);

  assert.deepEqual(lanes.other, [span(9, 10)]);
  assert.deepEqual(countedBreakdown(future, 24).rows.map(({ id, seconds }) => ({ id, seconds })), [
    { id: "other", seconds: 3600 },
  ]);
});

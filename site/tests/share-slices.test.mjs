import assert from "node:assert/strict";
import test from "node:test";
import { CATEGORY, colourMap, countedKindRows, MAX_SLICES, OTHER_COLOUR, OTHER_ID, shareSlices, totalsBy, weeksByProject } from "../src/app/analytics.ts";
import { CLASSES, countedClassDisplay } from "../src/app/format.ts";

const totals = (...counted) => counted.map((counted_s, i) => ({ name: `p${i}`, counted_s }));

test("a share donut keeps every name up to the limit and leaves out names with no counted time", () => {
  const slices = shareSlices([...totals(50, 40, 30), { name: "idle", counted_s: 0 }], ["p0", "p1", "p2"]);
  assert.deepEqual(slices.map((s) => s.name), ["p0", "p1", "p2"]);
  assert.deepEqual(slices.map((s) => s.colour), CATEGORY.slice(0, 3));
});

test("past the limit the largest five keep a slice and the rest become one grey Other", () => {
  const slices = shareSlices(totals(70, 60, 50, 40, 30, 20, 10), []);
  assert.equal(slices.length, MAX_SLICES);
  assert.deepEqual(slices.slice(0, 5).map((s) => s.name), ["p0", "p1", "p2", "p3", "p4"]);
  assert.deepEqual(slices[5], { name: OTHER_ID, seconds: 30, colour: OTHER_COLOUR });
});

test("a name keeps its colour from the whole history when other names drop out", () => {
  const colours = colourMap(["b"], ["a", "b", "c"]);
  assert.equal(colours.get("b"), CATEGORY[1]);
  // A name the history does not know takes the first free colour instead of an undefined one.
  assert.equal(colourMap(["future"], ["a", "b"]).get("future"), CATEGORY[0]);
});

test("every kind of counted time gets a colour, including kinds past the eighth and kinds a newer server adds", () => {
  const kinds = [{ name: "other", counted_s: 30 }, { name: "trip", counted_s: 20 }, { name: "future_kind", counted_s: 10 }];
  const slices = shareSlices(kinds, Object.keys(CLASSES));
  assert.deepEqual(slices.map((s) => s.name), ["other", "trip", "future_kind"]);
  for (const slice of slices) assert.ok(CATEGORY.includes(slice.colour), `${slice.name} has a palette colour`);
  assert.equal(new Set(slices.map((s) => s.colour)).size, 3);
  assert.equal(countedClassDisplay("future_kind").label, "Other");
});

test("the kind rows in Trends are coloured like the kinds donut, with grey for the kinds it folds into Other", () => {
  const kinds = ["interaction", "docs", "typing", "reading", "editing", "testing", "terminal", "trip"];
  const entries = kinds.map((kind, i) => ({
    date: "2026-12-14", hour: 9, project: "p", language: "", editor: "", os: "", kind, counted_s: 80 - i * 10, agent_s: 0,
  }));
  const donut = new Map(shareSlices(totalsBy(entries, "kind"), Object.keys(CLASSES)).map((s) => [s.name, s.colour]));
  const rows = countedKindRows(entries);
  assert.equal(rows.length, kinds.length);
  for (const row of rows) assert.equal(row.color, donut.get(row.key) ?? OTHER_COLOUR, `${row.key} colour`);
  assert.equal(rows.at(-1).color, OTHER_COLOUR);
});

test("weekly project bars use the same colours as the projects donut", () => {
  const entries = totals(70, 60, 50, 40, 30, 20, 10).map(({ name, counted_s }) => ({
    date: "2026-12-14", hour: 9, project: name, language: "", editor: "", os: "", kind: "editing", counted_s, agent_s: 0,
  }));
  const order = entries.map((e) => e.project);
  const donut = new Map(shareSlices(totals(70, 60, 50, 40, 30, 20, 10), order).map((s) => [s.name, s.colour]));
  const split = weeksByProject(entries, ["2026-12-14"], order);
  for (const series of split.series.filter((s) => s.id !== OTHER_ID)) assert.equal(series.colour, donut.get(series.id));
  assert.equal(split.series.at(-1).colour, OTHER_COLOUR);
  assert.equal(split.weeks[0].total, 280);
});

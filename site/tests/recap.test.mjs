import assert from "node:assert/strict";
import { test } from "node:test";
import { columnLabels, pictureColumns, namesForPicture, periodQuery, periodTitle } from "../src/app/recap.ts";

const projects = [{ project: "open", counted_s: 2 }, { project: "secret", counted_s: 1 }, { project: "old-name", counted_s: 1 }];
const hiding = (hide_projects) => ({
  profile: { hide_projects },
  projects: [{ id: "open", hidden: false, merged: [] }, { id: "secret", hidden: true, merged: ["old-name"] }],
});

test("a hidden project is never offered for the picture", () => {
  assert.deepEqual(namesForPicture(projects, hiding(false)).map((p) => p.project), ["open"]);
  assert.deepEqual(namesForPicture(projects, hiding(true)), []);
  assert.deepEqual(namesForPicture(projects, null), []);
});

test("periods are named and stepped", () => {
  assert.equal(periodTitle({ kind: "month", from: "2026-12-01" }), "December 2026");
  assert.equal(periodTitle({ kind: "year", from: "2026-01-01" }), "2026");
  assert.equal(periodQuery("month", "2027-01-01", -1), "month=2026-12");
  assert.equal(periodQuery("month", "2026-12-01", 1), "month=2027-01");
  assert.equal(periodQuery("year", "2026-01-01", -1), "year=2025");
});

test("the picture labels every month, and every seventh day of a month", () => {
  assert.deepEqual(columnLabels([{ key: "0", label: "Jan" }, { key: "1", label: "Feb" }], true), ["Jan", "Feb"]);
  const days = Array.from({ length: 9 }, (_, i) => ({ key: `2026-12-0${i + 1}`, label: "" }));
  assert.deepEqual(columnLabels(days, false), ["1", "", "", "", "", "", "", "8", ""]);
});

test("a month that has only begun still has all its days on the picture", () => {
  const recap = { from: "2027-01-01", to: "2027-01-31", month_seconds: null, days: [{ date: "2027-01-01", counted_s: 5 }] };
  const columns = pictureColumns(recap);
  assert.equal(columns.length, 31);
  assert.deepEqual(columns.at(-1), { key: "2027-01-31", label: "", counted_s: 0 });
});

import assert from "node:assert/strict";
import { test } from "node:test";
import { namesForPicture, periodQuery, periodTitle } from "../src/app/recap.ts";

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

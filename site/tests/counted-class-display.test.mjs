import assert from "node:assert/strict";
import test from "node:test";
import { CLASSES, countedClassDisplay } from "../src/app/format.ts";

test("project totals identify the V10 interaction and documentation kinds", () => {
  assert.equal(countedClassDisplay("interaction").label, "Observed interaction");
  assert.equal(countedClassDisplay("docs").label, "Documentation");
  assert.equal(countedClassDisplay("editing").label, "Editing");
});

test("project totals can display unknown kinds and object property names", () => {
  for (const id of ["future_counter", "constructor", "__proto__", "toString"]) {
    assert.equal(countedClassDisplay(id), CLASSES.other);
  }
});

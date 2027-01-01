import assert from "node:assert/strict";
import { test } from "node:test";
import { parseTags, tagsOf, withTag } from "../src/app/project-labels.ts";

test("tags typed in are trimmed, lower case and once each", () => {
  assert.deepEqual(parseTags(" Game, jam ,game,, "), ["game", "jam"]);
  assert.deepEqual(parseTags(""), []);
});

test("a tag narrows the list, and no tag keeps it all", () => {
  const rows = [{ name: "a", tags: ["jam", "game"] }, { name: "b" }, { name: "c", tags: ["game"] }];
  assert.deepEqual(tagsOf(rows), ["game", "jam"]);
  assert.deepEqual(withTag(rows, "jam").map((r) => r.name), ["a"]);
  assert.equal(withTag(rows, "").length, 3);
});

import assert from "node:assert/strict";
import { test } from "node:test";
import { branchRows, commitUrl } from "../src/app/project-time.ts";

test("a commit is linked only on GitHub", () => {
  assert.equal(commitUrl("https://github.com/a/b/", "abc"), "https://github.com/a/b/commit/abc");
  assert.equal(commitUrl("https://git.example.org/a/b", "abc"), null);
  assert.equal(commitUrl(null, "abc"), null);
});

test("time without a branch comes last, and nothing empty is listed", () => {
  const data = { branches: [{ branch: "main", counted_s: 600 }], other_branches_s: 0, no_branch_s: 900 };
  assert.deepEqual(branchRows(data).map((r) => r.label), ["main", "No branch reported"]);
  assert.deepEqual(branchRows({ branches: [], other_branches_s: 0, no_branch_s: 0.2 }), []);
});

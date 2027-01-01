import assert from "node:assert/strict";
import { test } from "node:test";
import { linksToSave, othersSee } from "../src/app/sharing.ts";

test("empty link fields are dropped, https is added, and a kept address keeps its label", () => {
  const before = [{ label: "My site", url: "https://example.com/me" }];
  assert.deepEqual(linksToSave([" https://example.com/me ", "", "two.example.org", "http://x.org"], before), [
    { label: "My site", url: "https://example.com/me" },
    { label: "", url: "https://two.example.org" },
    { label: "", url: "http://x.org" },
  ]);
});

test("the summary names only what is switched on", () => {
  const off = { projects: false, languages: false, activity: false, streak: false, ai_tools: false, links: [] };
  assert.equal(othersSee(off).length, 3);
  assert.ok(othersSee({ ...off, projects: true }).includes("your projects"));
});

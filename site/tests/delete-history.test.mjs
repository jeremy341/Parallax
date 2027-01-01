import assert from "node:assert/strict";
import { test } from "node:test";
import { previewPath, whatGoes } from "../src/app/delete-history.ts";

const none = { counted_s: 0, agent_s: 0, days: 0, events: 0, commits: 0, heartbeats: 0, records_kept: 0, confirm: "delete" };

test("the preview is asked for days or for a project, never both", () => {
  assert.equal(previewPath({ from: "2026-12-01", to: "2026-12-02" }), "/api/app/history/preview?from=2026-12-01&to=2026-12-02");
  assert.equal(previewPath({ project: "ada/game" }), "/api/app/history/preview?project=ada%2Fgame");
});

test("what goes is said plainly, and nothing there offers nothing to delete", () => {
  assert.equal(whatGoes({ ...none, counted_s: 3600, days: 2, commits: 1, events: 5 }), "1h 0m counted on 2 days, 1 commit");
  assert.equal(whatGoes({ ...none, events: 5 }), "Recorded activity with no counted time");
  assert.equal(whatGoes(none), "");
});

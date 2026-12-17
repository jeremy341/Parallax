import assert from "node:assert/strict";
import test from "node:test";
import * as analytics from "../src/app/analytics.ts";

test("an empty filtered history does not report overlap as zero", () => {
  assert.deepEqual(analytics.perDay([], ["2026-12-17"]), [
    { date: "2026-12-17", counted_s: 0, agent_s: 0, together_s: undefined },
  ]);
});

test("a future counted kind remains visible in the trend breakdown", () => {
  assert.equal(typeof analytics.countedKindRows, "function");
  const rows = analytics.countedKindRows([{
    date: "2026-12-17", hour: 9, project: "", language: "", editor: "", os: "",
    kind: "future_kind", counted_s: 60, agent_s: 0,
  }]);

  assert.deepEqual(rows, [{
    key: "future_kind", label: "Other", seconds: 60,
    note: "Counted by the rule.", color: analytics.CATEGORY[0],
  }]);
});

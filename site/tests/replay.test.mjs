import assert from "node:assert/strict";
import test from "node:test";
import { atMoment, byComputer, languagesIn, stretches } from "../src/app/replay.ts";

const spans = [
  { start_s: 3600, end_s: 7200, project: "a", kind: "editing" },
  { start_s: 9000, end_s: 9600, project: "b", kind: "testing" },
];

test("a replay counts only what had happened by the chosen moment", () => {
  assert.equal(atMoment(spans, 3000).total, 0);
  const half = atMoment(spans, 5400);
  assert.deepEqual([half.total, half.projects.get("a"), half.now?.project], [1800, 1800, "a"]);
  assert.equal(atMoment(spans, 8000).now, undefined);
  const all = atMoment(spans, 86_400);
  assert.deepEqual([all.total, all.projects.get("b"), all.kinds.get("editing")], [4200, 600, 3600]);
});

const at = (start_s, end_s, project = "a", computer = 0) => ({ start_s, end_s, project, kind: "editing", computer });

test("a stretch is one project on one computer with only short pauses", () => {
  const got = stretches([at(0, 600), at(900, 1000), at(1301, 1400), at(1400, 1500, "b"), at(1500, 1600, "b", 1)]);
  assert.deepEqual(got.map((s) => [s.project, s.computer, s.start_s, s.end_s, s.seconds]), [
    ["a", 0, 0, 1000, 700], ["a", 0, 1301, 1400, 99], ["b", 0, 1400, 1500, 100], ["b", 1, 1500, 1600, 100],
  ]);
});

test("languages are summed for the chosen spans alone", () => {
  const pieces = [{ start_s: 0, end_s: 100, language: "Rust" }, { start_s: 700, end_s: 800, language: "Go" }, { start_s: 950, end_s: 990, language: "Rust" }];
  assert.deepEqual([...languagesIn([at(0, 600), at(900, 1000)], pieces)], [["Rust", 140]]);
});

test("each computer gets its own stretches, the longest first", () => {
  const span = (start_s, end_s, computer) => ({ start_s, end_s, project: "a", kind: "editing", computer });
  const rows = byComputer({ computers: ["laptop", ""], spans: [span(0, 60, 0), span(60, 600, 1), span(600, 660, 0)] });
  assert.deepEqual(rows, [{ key: "1", label: "Unnamed computer", value: 540 }, { key: "0", label: "laptop", value: 120 }]);
  assert.deepEqual(byComputer({ computers: [], spans: [] }), []);
});

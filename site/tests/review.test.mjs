import assert from "node:assert/strict";
import test from "node:test";
import { approvableSecs, cutMs, daysBetween, decisionBody, emptyDraft, missing, reasonCodes, statusWord, webLink } from "../src/app/submit/logic.ts";
import { byDays } from "../src/app/submit/time.ts";

const span = (from, to) => ({ start_ms: from * 1000, end_ms: to * 1000 });
const stretches = [span(0, 3600), span(5000, 8600)];
const draft = (over) => ({ ...emptyDraft(), ...over });

test("only counted time inside a cut is taken off, and overlaps count once", () => {
  assert.equal(cutMs(stretches, [span(3000, 5600)]), 1_200_000);
  assert.equal(cutMs(stretches, [span(0, 1000), span(500, 1500)]), 1_500_000);
  assert.equal(cutMs([span(0, 100), span(50, 100)], [span(0, 100)]), 100_000);
});

test("approved time is at most the claim and at most what is left after the cuts", () => {
  assert.equal(approvableSecs(3600, 7200, stretches, []), 3600);
  assert.equal(approvableSecs(7200, 7200, stretches, [span(0, 3600)]), 3600);
});

test("reasons follow the outcome, and everything claimed needs none", () => {
  assert.deepEqual(reasonCodes("approved", false), []);
  assert.ok(reasonCodes("approved", true).includes("other_work"));
  assert.ok(reasonCodes("changes", false).includes("demo_missing"));
  assert.ok(reasonCodes("rejected", false).includes("not_own_work"));
});

test("what is missing is said before sending", () => {
  assert.deepEqual(missing(draft(), 3600, 3600), ["Choose an outcome"]);
  assert.deepEqual(missing(draft({ outcome: "approved" }), 3600, 3600), []);
  assert.equal(missing(draft({ outcome: "approved" }), 3600, 1800).length, 2);
  assert.equal(missing(draft({ outcome: "rejected" }), 3600, 3600).length, 2);
  assert.deepEqual(missing(draft({ outcome: "changes", reasons: ["other"], message: "Please add a screen." }), 3600, 3600), []);
  assert.ok(missing(draft({ outcome: "approved", approved_secs: 4000 }), 3600, 3600)[0].includes("more than"));
  // A reason left over from another outcome does not count.
  assert.ok(missing(draft({ outcome: "changes", reasons: ["not_own_work"], message: "x" }), 3600, 3600).includes("Choose at least one reason"));
});

test("a decision only carries what its outcome can", () => {
  const cuts = [{ ...span(0, 60), reason: "time_not_shown" }];
  const sent = decisionBody(draft({ outcome: "changes", cuts, reasons: ["demo_missing", "not_own_work"], message: " hi " }), 3600, 3540);
  assert.deepEqual([sent.cuts, sent.reasons, sent.message, "approved_secs" in sent], [[], ["demo_missing"], "hi", false]);
  const approved = decisionBody(draft({ outcome: "approved", cuts, reasons: ["time_not_shown"] }), 3600, 3540);
  assert.deepEqual([approved.approved_secs, approved.cuts.length, approved.reasons], [3540, 1, ["time_not_shown"]]);
});

test("a held decision reads as in review, and unknown words never show raw", () => {
  assert.equal(statusWord("second_look"), "In review");
  assert.equal(statusWord("waiting"), "In review");
  assert.equal(statusWord("rejected"), "Not accepted");
  assert.equal(statusWord("something_new"), "In review");
});

test("days with nothing keep their place, and only web addresses become links", () => {
  assert.deepEqual(daysBetween("2026-02-27", "2026-03-01"), ["2026-02-27", "2026-02-28", "2026-03-01"]);
  assert.equal(webLink("javascript:alert(1)"), null);
  assert.equal(webLink("data:text/html,x"), null);
  assert.equal(webLink("https://example.com/a"), "https://example.com/a");
});

test("approved time is worked out in milliseconds and cut to whole seconds once, as the server does", () => {
  const fraction = [span(0, 1000.6), span(2000, 3000.6)];
  // 2001.2 counted, 500.4 left out: 1500.8, not 2001 less 500.
  assert.equal(approvableSecs(9000, 2001, fraction, [span(0, 500.4)]), 1500);
  assert.equal(approvableSecs(9000, 2001, fraction, []), 2001);
  // With stretches not listed, the server's total is all there is.
  assert.equal(approvableSecs(9000, 4000, fraction, [span(0, 500.4)], 3), 3499);
});

test("a stretch left out gives its reason for the fewer hours", () => {
  const cuts = [{ ...span(0, 600), reason: "other_work" }];
  const fewer = draft({ outcome: "approved", cuts, message: "One stretch was other work." });
  assert.deepEqual(missing(fewer, 3600, 3000), []);
  assert.deepEqual(decisionBody(fewer, 3600, 3000).reasons, ["other_work"]);
  // All that was claimed is still approved: no reason goes with it.
  assert.deepEqual(decisionBody(draft({ outcome: "approved", cuts }), 3000, 3000).reasons, []);
  assert.ok(missing(draft({ outcome: "approved", approved_secs: 60 }), 3600, 3600).includes("Choose at least one reason"));
});

test("a stretch over midnight is split between the two days of that timezone", () => {
  const at = (text) => Date.parse(text);
  const rows = byDays([{ start_ms: at("2026-12-01T22:30:00Z"), end_ms: at("2026-12-02T00:30:00Z"), kind: "editing" }], "Europe/Berlin");
  assert.deepEqual(rows.map((r) => [r.day, r.start_ms, r.end_ms]), [
    ["2026-12-01", at("2026-12-01T22:30:00Z"), at("2026-12-01T23:00:00Z")],
    ["2026-12-02", at("2026-12-01T23:00:00Z"), at("2026-12-02T00:30:00Z")],
  ]);
  assert.equal(byDays([{ start_ms: at("2026-12-01T22:00:00Z"), end_ms: at("2026-12-01T23:00:00Z") }], "Europe/Berlin").length, 1);
});

import assert from "node:assert/strict";
import test from "node:test";
import {
  addressProblem, approvableSecs, canLeaveOut, cutMs, daysBetween, decisionBody, emptyDraft, insertReply, keyAction, missing, parseRoute, reasonCodes, routeHref, slugify, SLUG_PATTERN, statusWord, webLink, nextList, whyNothing,
} from "../src/app/programs/logic.ts";
import { byDays, day, when } from "../src/app/programs/time.ts";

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

test("reviewers see the second look as its own state, and unknown words never show raw", () => {
  assert.equal(statusWord("second_look"), "Second look");
  assert.equal(statusWord("rejected"), "Not accepted");
  assert.equal(statusWord("something_new"), "Waiting");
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

test("a removed program can be answered but not approved", () => {
  assert.equal(missing(draft({ outcome: "approved" }), 3600, 3600, false)[0].startsWith("This can't be approved"), true);
  assert.deepEqual(missing(draft({ outcome: "changes", reasons: ["unfinished"], message: "Connect again." }), 3600, 3600, false), []);
});

test("a saved reply goes under what is written", () => {
  const reply = { name: "README", text: "Please add a README." };
  assert.equal(insertReply("", reply), "Please add a README.");
  assert.equal(insertReply("Hello.\n\n", reply), "Hello.\n\nPlease add a README.");
  assert.equal(insertReply("x".repeat(3999), reply).length, 4000);
});

test("the address names the program, view and submission", () => {
  assert.deepEqual(parseRoute("/programs/?program=summer&view=submission&id=12"),
    { program: "summer", view: "submission", id: 12, invite: null, show: "waiting", q: "" });
  assert.equal(parseRoute("/programs/?program=summer&view=submission&id=x").view, "queue");
  assert.equal(parseRoute("/programs/?view=nonsense&show=never").view, "queue");
  assert.equal(parseRoute("/programs/?view=nonsense&show=never").show, "waiting");
  assert.equal(parseRoute("/programs/?invite=abc").invite, "abc");
});

test("links inside the tool keep the sample flag and leave out what is usual", () => {
  assert.equal(routeHref("/programs/", { program: "summer", view: "queue", show: "waiting" }), "/programs/?program=summer");
  assert.equal(routeHref("/programs/?demo=1&view=team", { program: "summer", view: "submission", id: 3, show: "appeal" }),
    "/programs/?demo=1&program=summer&view=submission&id=3&show=appeal");
  assert.equal(routeHref("/programs/?program=summer", {}), "/programs/");
  const to = { program: "night", view: "queue", show: "done", q: "a & b" };
  const read = parseRoute(routeHref("/programs/", to));
  assert.deepEqual([read.program, read.show, read.q], ["night", "done", "a & b"]);
});

test("keys do nothing while typing, except Ctrl or Cmd with Enter", () => {
  assert.equal(keyAction({ key: "n" }, false), "next");
  assert.equal(keyAction({ key: "?" }, false), "keys");
  assert.equal(keyAction({ key: "2" }, false), "changes");
  assert.equal(keyAction({ key: "n" }, true), null);
  assert.equal(keyAction({ key: "?" }, true), null);
  assert.equal(keyAction({ key: "Enter", ctrlKey: true }, true), "confirm");
  assert.equal(keyAction({ key: "Enter", metaKey: true }, false), "confirm");
  assert.equal(keyAction({ key: "Enter" }, false), null);
  assert.equal(keyAction({ key: "n", ctrlKey: true }, false), null);
  assert.equal(keyAction({ key: "n", altKey: true }, false), null);
  assert.equal(keyAction({ key: "n", repeat: true }, false), null);
});

test("slugs made from a name are ones the form accepts", () => {
  const pattern = new RegExp(`^(?:${SLUG_PATTERN})$`, "v");
  assert.equal(slugify("Summer of Making 2027!"), "summer-of-making-2027");
  assert.equal(slugify("  Été — jam  "), "ete-jam");
  assert.ok(pattern.test(slugify("x".repeat(60))));
  assert.ok(!pattern.test("-x"));
});

test("return addresses are checked early", () => {
  assert.equal(addressProblem("https://program.example/callback"), null);
  assert.equal(addressProblem("http://localhost:3000/callback"), null);
  assert.equal(addressProblem("http://[::1]:8/cb"), null);
  for (const bad of ["http://program.example/cb", "https://program.example/cb?x=1", "https://program.example/#", "https://10.0.0.1/cb", "https://intranet/cb", "myapp://cb", "cb"]) {
    assert.ok(addressProblem(bad), bad);
  }
});

test("a stretch can only be left out where the evidence is counted time, not one long span", () => {
  assert.equal(canLeaveOut("no_long_break"), false);
  assert.equal(canLeaveOut("regular_prompts"), false);
  for (const id of ["copied_record", "dense_input", "regular_input", "late_upload"]) assert.ok(canLeaveOut(id), id);
});

test("when nothing is free although the list is not empty, the reason is said", () => {
  const free = { claim: null };
  const theirs = { claim: { by: "x", mine: false, until_ms: 1 } };
  assert.equal(nextList("done"), "waiting");
  assert.equal(nextList("appeal"), "appeal");
  assert.match(whyNothing("waiting", [theirs, theirs]), /Someone else/);
  assert.match(whyNothing("appeal", [theirs, free]), /decided by you; someone else has to answer/);
  assert.match(whyNothing("second_look", [free]), /someone else has to confirm/);
  assert.equal(whyNothing("waiting", []), "Nothing is free to review here.");
});

test("dates read as 14 Dec, and evidence without times shows its day", () => {
  assert.equal(day("2026-12-14"), "14 Dec");
  assert.equal(when({ day: "2026-12-14", start_ms: null, end_ms: null }, "Europe/Berlin"), "14 Dec");
  assert.equal(when({ day: null, start_ms: Date.parse("2026-12-14T10:00:00Z"), end_ms: Date.parse("2026-12-14T11:00:00Z") }, "Europe/Berlin"), "14 Dec, 11:00 – 12:00");
});

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { banLine, banNote, date, range, reviewState, statusWord, when } from "../src/app/review-state.ts";

const review = (over) => ({ status: "waiting", appeal: null, ...over });

test("a participant's review says in review, closed, or that an appeal waits", () => {
  assert.equal(reviewState(review()).label, "In review");
  assert.equal(reviewState(review({ status: "second_look", connected: false })).label, "Closed: you removed this program.");
  assert.equal(reviewState(review({ status: "rejected", connected: false })).label, null);
  assert.equal(reviewState(review({ status: "rejected", appeal: { answered_ms: null } })).label, "Appeal waiting");
});

test("asking for another look is offered only while the server gives a date", () => {
  assert.equal(reviewState(review({ status: "rejected" }), 1000).until, null);
  assert.equal(reviewState(review({ status: "rejected", appeal_until_ms: 2000 }), 1000).until, 2000);
  assert.equal(reviewState(review({ status: "rejected", appeal_until_ms: 2000 }), 3000).until, null);
  assert.equal(reviewState(review({ status: "rejected", appeal_until_ms: 2000, connected: false }), 1000).until, null);
});

test("Connected apps and the privacy page name everything the hours permission reads", () => {
  for (const file of ["../src/app/ConnectedApps.tsx", "../src/content/docs/docs/privacy.md"]) {
    const text = readFileSync(new URL(file, import.meta.url), "utf8");
    for (const part of ["every stretch of counted time with its start and end", "repository and languages", "kinds of work", "agent runtime", "streak", "trust level", "Hidden projects are not named"]) {
      assert.ok(text.includes(part), `${file}: ${part}`);
    }
  }
});

test("a status reads as words, and unknown ones never show raw", () => {
  assert.equal(statusWord("rejected"), "Not accepted");
  assert.equal(statusWord("changes"), "Changes asked");
  assert.equal(statusWord("something_new"), "Waiting");
});

test("dates read as 14 Dec, and evidence without times shows its day", () => {
  const at = (text) => Date.parse(text);
  assert.equal(date(at("2026-12-14T23:30:00Z"), "Europe/Berlin"), "15 Dec");
  assert.equal(when({ day: "2026-12-14", start_ms: null, end_ms: null }, "Europe/Berlin"), "14 Dec");
  assert.equal(when({ day: null, start_ms: null, end_ms: null }, "Europe/Berlin"), "");
  assert.equal(when({ day: null, start_ms: at("2026-12-14T10:00:00Z"), end_ms: at("2026-12-14T11:00:00Z") }, "Europe/Berlin"), "14 Dec, 11:00 – 12:00");
  assert.equal(range(at("2026-12-14T22:30:00Z"), at("2026-12-15T00:30:00Z"), "Europe/Berlin"), "14 Dec, 23:30 – 15 Dec, 01:30");
});

test("a program's ban says when it ends, or that it has no end date", () => {
  assert.equal(banLine("Summer Games", { until_ms: null }, "UTC"), "Summer Games has banned you from that program only, with no end date.");
  assert.match(banLine("Summer Games", { until_ms: Date.parse("2027-01-05T12:00:00Z") }, "UTC"), /only, until 5 Jan 2027\.$/);
});

test("a ban that outlasts an approved appeal still shows its message and whom to ask", () => {
  const ban = { message: "The time was made by a script." };
  assert.deepEqual(banNote("Summer Games", { status: "approved", decision: { message: "Looked again." }, ban }), {
    message: ban.message, ask: "Ask Summer Games about it.",
  });
  // While the ban's own answer is shown, its words are not repeated.
  assert.deepEqual(banNote("Summer Games", { status: "rejected", decision: { message: ban.message }, ban }), { message: null, ask: null });
  assert.equal(banNote("Summer Games", { status: "approved", decision: null, ban: null }), null);
});

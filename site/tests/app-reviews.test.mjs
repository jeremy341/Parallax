import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { reviewState } from "../src/app/review-state.ts";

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

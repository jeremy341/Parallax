import assert from "node:assert/strict";
import { test } from "node:test";
import { endpointState, eventName, logTime } from "../src/app/account-access.ts";

const endpoint = { disabled: false, failure_streak: 0, last_status: 200, last_attempt_at: "2027-01-01T06:00:00Z" };
const when = () => "then";

test("an endpoint says what happened last", () => {
  assert.equal(endpointState(endpoint, when), "Working. Last sent then (answer 200).");
  assert.equal(endpointState({ ...endpoint, last_attempt_at: null, last_status: null }, when), "Nothing sent yet.");
  assert.equal(endpointState({ ...endpoint, failure_streak: 1, last_status: null }, when), "Failing: 1 try in a row. Last error: no answer, then.");
  assert.match(endpointState({ ...endpoint, disabled: true, failure_streak: 10, last_status: 500 }, when), /^Switched off.*answer 500/);
});

test("events have plain names, unknown ones keep theirs", () => {
  assert.equal(eventName("day.summary"), "Daily summary");
  assert.equal(eventName("later.event"), "later.event");
});

test("a staff review shows its day and nothing finer", () => {
  const at = Date.UTC(2027, 0, 1, 23, 30) / 1000;
  assert.equal(logTime(at, "review.view", "UTC"), "1 Jan 2027");
  assert.equal(logTime(at, "api_token.create", "Europe/Berlin"), "2 Jan 2027, 00:30");
});

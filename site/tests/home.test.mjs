import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { exampleClock, exampleCountedSeconds, exampleDay } from "../src/lib/example-day.ts";

test("the home page's example day is one the graph can draw, with the figure its columns add up to", () => {
  assert.ok(exampleDay.minutes.every((minutes) => Number.isInteger(minutes) && minutes >= 0 && minutes <= 60));
  assert.ok(exampleDay.from >= 0 && exampleDay.from + exampleDay.minutes.length <= 24);
  assert.equal(exampleCountedSeconds, exampleDay.minutes.reduce((a, b) => a + b, 0) * 60);
  assert.equal(exampleClock(0), "09:00");
});

test("the home page says the day is an example, and draws nobody's log", () => {
  const page = readFileSync(new URL("../src/components/home/Below.tsx", import.meta.url), "utf8");
  assert.match(page, /Example day/);
  assert.match(page, /not anyone’s data/);
  assert.doesNotMatch(page, /day\.json|real day/);
});

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { hourlyBins } from "../src/lib/hours.ts";

const day = JSON.parse(readFileSync(new URL("../src/data/day.json", import.meta.url), "utf8"));

test("the home page's columns add up to the day's counted time, none over an hour", () => {
  const hours = hourlyBins(day.bins, day.binSeconds);
  assert.equal(hours.length, Math.ceil(day.spanSeconds / 3600));
  // The export rounds each ten-minute bin to whole seconds.
  assert.ok(Math.abs(hours.reduce((a, b) => a + b, 0) - day.countedSeconds) <= day.bins.length / 2);
  assert.ok(hours.every((seconds) => seconds >= 0 && seconds <= 3600));
});

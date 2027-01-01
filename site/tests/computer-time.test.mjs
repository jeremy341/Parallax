import assert from "node:assert/strict";
import { test } from "node:test";
import { lastDays } from "../src/app/computer-time.ts";

const data = {
  computers: [{ id: 1, name: "laptop", os: "windows" }, { id: 2, name: "", os: "linux" }],
  days: [{ date: "2026-12-31", total_s: 100, computers_s: [0, 100] }, { date: "2027-01-01", total_s: 500, computers_s: [400, 200] }],
};

test("computers are set side by side and the total is the server's, not their sum", () => {
  assert.deepEqual(lastDays(data, 1), { total_s: 500, rows: [{ key: "1", label: "laptop", value: 400 }, { key: "2", label: "Unnamed computer", value: 200 }] });
  assert.deepEqual(lastDays(data, 7).rows.map((r) => r.value), [400, 300]);
});

test("a computer with no time in the range is left out", () => {
  assert.deepEqual(lastDays({ computers: data.computers, days: data.days.slice(0, 1) }, 30).rows.map((r) => r.key), ["2"]);
});

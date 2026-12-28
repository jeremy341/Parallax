import assert from "node:assert/strict";
import test from "node:test";
import { kairosTotal, parallaxTotal, readTrackerExport, parseTrackerExport, sameRange } from "../src/app/sourceComparison.ts";

const day = "2026-11-27";
const next = "2026-11-28";
const now = Date.parse("2026-11-28T04:00:00Z") / 1000;

test("Kairos sums credited buckets but not agent time, and retains no identity or detailed activity", () => {
  const actual = parseTrackerExport({
    format: "kairos-export", version: 1, exported_at: now,
    profile: { timezone: "America/Los_Angeles", email: "not-retained@example.test" },
    days: [
      { day, class: "editing", project: "/private/file", seconds: 3600 },
      { day, class: "testing", project: "/private/other", seconds: 60 },
      { day, class: "agent", seconds: 3000 },
    ],
    events: [{ event: "A private prompt" }],
  }, "kairos");
  assert.deepEqual(actual, { source: "kairos", through: day, days: [[day, 3660]] });
  assert.deepEqual(kairosTotal(actual, { start: day, end: next }), { start: day, end: day, seconds: 3660 });
  assert.equal(kairosTotal(actual, { start: next, end: next }), undefined);
});

test("Hackatime uses the exact provider-computed export duration and dates, not raw timestamps", () => {
  const actual = parseTrackerExport({
    export_info: { exported_at: next + "T12:00:00Z", date_range: { start_date: day, end_date: next }, total_heartbeats: 1, total_duration_seconds: 7199 },
    heartbeats: [{ time: "1900-01-01", entity: "/secret", ai_session: "private" }],
  }, "hackatime");
  assert.deepEqual(actual, { source: "hackatime", total: { start: day, end: next, seconds: 7199 } });
  assert.equal(sameRange(actual.total, { start: day, end: day }), false);
});

test("zero totals are valid, but malformed dates, swapped files, and mismatched heartbeat counts are rejected", () => {
  const exportInfo = {
    exported_at: next + "T12:00:00Z", date_range: { start_date: next, end_date: next }, total_heartbeats: 0, total_duration_seconds: 0,
  };
  const actual = parseTrackerExport({ export_info: exportInfo, heartbeats: [] }, "hackatime");
  assert.equal(actual.total.seconds, 0);
  assert.throws(() => parseTrackerExport({ days: [] }, "hackatime"));
  assert.throws(() => parseTrackerExport({ export_info: exportInfo, heartbeats: [] }, "kairos"));
  assert.throws(() => parseTrackerExport({ export_info: { ...exportInfo, total_heartbeats: 1 }, heartbeats: [] }, "hackatime"));
  assert.throws(() => parseTrackerExport({ export_info: { ...exportInfo, date_range: { start_date: "2026-11-31", end_date: "2026-12-02" } }, heartbeats: [] }, "hackatime"));
});

test("the comparison does not present partial Parallax data as the total for a whole range", () => {
  const days = [{ date: day, counted_s: 3600 }, { date: next, counted_s: 0 }];
  assert.equal(parallaxTotal(days, ["2026-11-26", day, next]), undefined);
  assert.deepEqual(parallaxTotal(days, [day, next]), { start: day, end: next, seconds: 3600 });
});

test("local file handling bounds input and gives a clear unzip hint", async () => {
  await assert.rejects(readTrackerExport(new Blob([new Uint8Array([0x50, 0x4b, 3, 4])]), "hackatime"), /Unzip/);
  await assert.rejects(readTrackerExport(new Blob([new Uint8Array(32 * 1024 * 1024 + 1)]), "kairos"), /32 MB/);
  await assert.rejects(readTrackerExport(new Blob(["not JSON"]), "kairos"), /readable JSON/);
});

test("a Hackatime export of any size is read from its totals at the start, and a cut-off one is refused", async () => {
  const info = { exported_at: next + "T12:00:00Z", date_range: { start_date: day, end_date: next }, total_heartbeats: 900_000, total_duration_seconds: 7199 };
  const head = `{"export_info":${JSON.stringify(info)},"heartbeats":[{"entity":"`;
  const rows = "a".repeat(33 * 1024 * 1024);
  const actual = await readTrackerExport(new Blob([head, rows, `"}]}`]), "hackatime");
  assert.deepEqual(actual, { source: "hackatime", total: { start: day, end: next, seconds: 7199 } });
  await assert.rejects(readTrackerExport(new Blob([head, rows]), "hackatime"), /export ZIP/);
  await assert.rejects(readTrackerExport(new Blob(['{"other":1,', rows, "]}"]), "hackatime"), /export ZIP/);
});

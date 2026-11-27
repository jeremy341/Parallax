import test from "node:test";
import assert from "node:assert/strict";
import { applyFilters, datesIn, filtersFrom, perDay, total, writeFilters } from "../src/app/analytics";
import { segments, lengthSeconds } from "../src/app/day";
import type { Entry, TodaySpan } from "../src/app/types";

const entry = (changes: Partial<Entry> = {}): Entry => ({
  date: "2026-11-28", hour: 12, project: "a", language: "Rust", editor: "VS Code", os: "linux", kind: "editing",
  counted_s: 60, agent_s: 45, together_s: 30, ...changes,
});

test("date ranges use calendar dates, including leap years and Monday weeks", () => {
  assert.deepEqual(datesIn("week", "2026-11-29"), ["2026-11-23","2026-11-24","2026-11-25","2026-11-26","2026-11-27","2026-11-28","2026-11-29"]);
  assert.equal(datesIn("365", "2024-03-01").length, 365);
  assert.deepEqual(datesIn("custom", "2024-03-01", "2024-02-28", "2024-03-01"), ["2024-02-28","2024-02-29","2024-03-01"]);
});

test("malformed, inverted and unbounded URL dates cannot fabricate or hang history", () => {
  for (const from of ["2026-02-30", "nonsense", "2026-13-01", "2026-1-1"]) assert.deepEqual(datesIn("custom", "2026-11-28", from, "2026-11-28"), []);
  assert.deepEqual(datesIn("custom", "2026-11-28", "2026-11-28", "2026-11-20"), []);
  assert.deepEqual(datesIn("365", "invalid"), []);
  const bounded = datesIn("custom", "2026-11-28", "1900-01-01", "2099-01-01");
  assert.equal(bounded.length, 365);
  assert.equal(bounded.at(-1), "2026-11-28");
});

test("multi-value filters are OR within a dimension and AND across dimensions", () => {
  const rows = [entry(), entry({project:"b"}), entry({project:"c"}), entry({project:"a",os:"windows"}), entry({date:"2026-11-27"})];
  const filters = filtersFrom(new URLSearchParams("project=a&project=b&project=a&os=linux"));
  assert.deepEqual(applyFilters(rows, filters, ["2026-11-28"]).map((x) => x.project), ["a","b"]);
  const params = new URLSearchParams("view=trends&project=old");
  writeFilters(params, filters);
  assert.deepEqual(params.getAll("project"), ["a","b"]);
  assert.equal(params.get("view"), "trends");
});

test("zero and not-reported overlap remain different", () => {
  assert.equal(total([entry({ together_s: 0 })]).together_s, 0);
  assert.equal(total([entry(), entry({ together_s: undefined })]).together_s, undefined);
  const days = perDay([entry()], ["2026-11-27","2026-11-28"]);
  assert.deepEqual(days.map((d) => [d.counted_s,d.agent_s,d.together_s]), [[0,0,0],[60,45,30]]);
  assert.equal(perDay([entry({together_s:undefined})], ["2026-11-28"])[0].together_s, undefined);
});

test("timeline boundaries union duplicate devices instead of adding their seconds", () => {
  const counted: TodaySpan[] = [{ start_h:0,end_h:100/3600,class:"editing" }, {start_h:0,end_h:100/3600,class:"editing"}];
  const agent = [{start_h:50/3600,end_h:150/3600}];
  const slices = segments(counted, undefined, agent);
  const bucket = { human:0, overlap:0, agent:0 };
  for (const slice of slices) bucket[slice.counted ? slice.agent ? "overlap" : "human" : "agent"] += (slice.end_h-slice.start_h)*3600;
  assert.ok(Math.abs(bucket.human-50) < 1e-8);
  assert.ok(Math.abs(bucket.overlap-50) < 1e-8);
  assert.ok(Math.abs(bucket.agent-50) < 1e-8);
});


import assert from "node:assert/strict";
import test from "node:test";
import "./resolve-ts.mjs";

const { addsUp, appsByProject, carve, hourColumns, inOrder, paceHours, runningTotal, tickLabel, timeScale, totalAt, usualStair } = await import("../src/lib/data/today.ts");

/** A span from and to minutes of the day. */
const span = (from, to, tool) => ({ start_h: from / 60, end_h: to / 60, class: "editing", project: "game", ...(tool ? { tool } : {}) });
const seconds = (n) => Math.round(n);
const sum = (list) => list.reduce((a, b) => a + b, 0);

test("no second is counted twice: where two spans overlap, the earlier one keeps it", () => {
  const pieces = carve([span(510, 550, "Zed"), span(480, 540, "Codex"), span(490, 500, "Zed")], 24);
  assert.deepEqual(pieces.map((p) => [p.tool, seconds(p.start_h * 60), seconds(p.end_h * 60)]), [["Codex", 480, 540], ["Zed", 540, 550]]);
});

test("hour columns split an interval at the hour and by app, and add up to the counted time", () => {
  const columns = hourColumns([span(580, 675, "Zed"), span(840, 870, "Codex"), span(870, 880)], 24);
  assert.deepEqual(columns.map((c) => c.hour), [9, 10, 11, 12, 13, 14]);
  assert.deepEqual(columns.map((c) => seconds(c.seconds / 60)), [20, 60, 15, 0, 0, 40]);
  assert.deepEqual([...columns[5].apps].map(([app, s]) => [app, seconds(s / 60)]), [["Codex", 30], ["", 10]]);
  assert.equal(seconds(sum(columns.map((c) => c.seconds))), (95 + 30 + 10) * 60);
});

test("there are at least six columns, padded back from the last counted hour", () => {
  assert.equal(hourColumns([span(22 * 60, 22 * 60 + 5)], 24)[0].hour, 17);
  assert.deepEqual(hourColumns([span(30, 40)], 24).map((c) => c.hour), [0, 1, 2, 3, 4, 5]);
  assert.deepEqual(hourColumns([], 24), []);
});

test("today's running total is flat between stretches and stops at now", () => {
  const line = runningTotal([span(600, 630), span(720, 735)], 24, 9, 13);
  assert.deepEqual(line.map((p) => [seconds(p.h * 60), seconds(p.seconds / 60)]), [[540, 0], [600, 0], [630, 30], [720, 30], [735, 45], [780, 45]]);
  assert.equal(seconds(totalAt(line, 10.25)), 15 * 60);
  assert.equal(seconds(totalAt(line, 11)), 30 * 60);
  assert.equal(seconds(totalAt(line, 23)), 45 * 60);
  assert.deepEqual(runningTotal([], 24, 9, 12), [{ h: 9, seconds: 0 }, { h: 12, seconds: 0 }]);
});

test("the usual day only steps up at the end of an hour and ends at its total", () => {
  const perHour = Array.from({ length: 24 }, (_, h) => (h === 9 ? 600 : h === 14 ? 1200 : 0));
  const stair = usualStair(perHour);
  assert.equal(totalAt(stair, 9.9), 0);
  assert.equal(totalAt(stair, 10), 600);
  assert.equal(totalAt(stair, 14.5), 600);
  assert.equal(totalAt(stair, 15), 1800);
  assert.deepEqual(stair.at(-1), { h: 24, seconds: 1800 });
});

test("the running total's axis reaches now, or the end of the day where there is a usual one", () => {
  assert.deepEqual(paceHours([9], 22.5, 24, false), { from: 9, to: 23 });
  assert.deepEqual(paceHours([9], 9.1, 24, false), { from: 4, to: 10 });
  assert.deepEqual(paceHours([0], 0.5, 24, false), { from: 0, to: 6 });
  assert.deepEqual(paceHours([10, 7], 12, 24, true), { from: 7, to: 24 });
  assert.deepEqual(paceHours([22], 22.5, 24, true), { from: 18, to: 24 });
  // Before the hour the usual day starts, with nothing counted yet.
  assert.deepEqual(paceHours([15], 8.5, 24, true), { from: 8, to: 24 });
  assert.deepEqual(paceHours([], 8.5, 24, true), { from: 8, to: 24 });
});

test("a time axis has a round top and at most four steps", () => {
  assert.deepEqual([0, 1800, 3600, 5400, 7200].map(tickLabel), ["0m", "30m", "1h", "1h 30m", "2h"]);
  assert.deepEqual(timeScale(11 * 60), { top: 900, ticks: [0, 300, 600, 900] });
  assert.deepEqual(timeScale(3600).ticks, [0, 900, 1800, 2700, 3600]);
  assert.deepEqual(timeScale(0), { top: 60, ticks: [0, 60] });
  for (const most of [1, 59, 4000, 40_000, 86_400]) {
    const { top, ticks } = timeScale(most);
    assert.ok(top >= most && ticks.length <= 5, `${most}`);
  }
});

test("projects are split by app from one day's history, in the page's order, with the rest last", () => {
  const entry = (date, project, editor, counted_s) => ({ date, project, editor, counted_s, agent_s: 999 });
  const apps = appsByProject(
    [entry("2026-01-02", "game", "Zed", 60), entry("2026-01-02", "game", "Codex", 30), entry("2026-01-02", "game", "Emacs", 5), entry("2026-01-01", "game", "Zed", 500)],
    "2026-01-02",
  );
  assert.deepEqual(inOrder(apps.get("game"), ["Codex", "Zed", " rest"]), [30, 60, 5]);
  assert.ok(addsUp(3000, 3030));
  assert.ok(!addsUp(3000, 3600));
});

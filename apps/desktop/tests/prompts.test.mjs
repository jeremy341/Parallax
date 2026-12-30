import assert from "node:assert/strict";
import test from "node:test";
import "./resolve-ts.mjs";

const { appShares, countScale, lengthByApp, promptDays, shortCount, usualWeek, wordsOf } = await import("../src/lib/data/prompts.ts");

const row = (date, agent, prompts, words) => ({ date, agent, prompts, words });

test("words are added up by day and by app, over the days asked for only", () => {
  const rows = [row("2026-12-01", "claude-code", 2, 40), row("2026-12-02", "claude-code", 1, 5), row("2026-12-02", "codex", 3, 90), row("2026-11-01", "codex", 9, 900)];
  const words = wordsOf(rows, ["2026-12-01", "2026-12-02", "2026-12-03"]);
  assert.deepEqual(words.days, [40, 95, 0]);
  assert.deepEqual(words.apps, [{ name: "Claude", prompts: 3, words: 45 }, { name: "Codex", prompts: 3, words: 90 }]);
});

test("length is words over prompts, longest first, and an app without word counts has none", () => {
  const { rows, missing } = lengthByApp([{ name: "Claude", prompts: 4, words: 40 }, { name: "Codex", prompts: 2, words: 90 }, { name: "OpenCode", prompts: 5, words: 0 }, { name: "Cursor", prompts: 0, words: 0 }]);
  assert.deepEqual(rows.map((r) => [r.name, r.average]), [["Codex", 45], ["Claude", 10]]);
  assert.deepEqual(missing, ["OpenCode"]);
});

test("a usual week averages each weekday over how often the range holds it", () => {
  // Dec 7 2026 is a Monday: two Mondays, one of them with nothing, and one Tuesday.
  const week = usualWeek([{ date: "2026-12-07", prompts: 10 }, { date: "2026-12-08", prompts: 3 }, { date: "2026-12-14", prompts: 0 }]);
  assert.equal(week.length, 7);
  assert.deepEqual(week[0], { days: 2, prompts: 10, average: 5 });
  assert.deepEqual(week[1], { days: 1, prompts: 3, average: 3 });
  assert.deepEqual(week[6], { days: 0, prompts: 0, average: 0 });
});

test("the days with prompts and the busiest one, the newest where two tie", () => {
  const days = [{ date: "a", prompts: 4 }, { date: "b", prompts: 0 }, { date: "c", prompts: 4 }];
  assert.deepEqual(promptDays(days), { active: 2, days: 3, busiest: { date: "c", prompts: 4 } });
  assert.equal(promptDays([{ date: "a", prompts: 0 }]).busiest, undefined);
});

test("the share bar keeps the largest apps and puts the rest together", () => {
  const apps = [1, 7, 6, 5, 4, 3, 2].map((prompts, i) => ({ name: `app${i}`, prompts }));
  assert.deepEqual(appShares(apps).map((a) => [a.name, a.prompts]), [["app1", 7], ["app2", 6], ["app3", 5], ["app4", 4], ["app5", 3], [" rest", 3]]);
  assert.equal(appShares(apps.slice(0, 2)).length, 2);
});

test("an axis of counts has a round top above its largest value", () => {
  assert.deepEqual(countScale(204), { top: 300, ticks: [0, 100, 200, 300] });
  assert.deepEqual(countScale(53897), { top: 60000, ticks: [0, 20000, 40000, 60000] });
  for (const most of [0, 1, 3, 9, 26, 99, 1000, 123456]) {
    const { top, ticks } = countScale(most);
    assert.ok(top >= most && ticks.length >= 2 && ticks.length <= 5 && ticks.every(Number.isInteger), `${most}: ${ticks}`);
  }
  assert.deepEqual([shortCount(0), shortCount(950), shortCount(20000), shortCount(2500)], ["0", "950", "20k", "2.5k"]);
});
